use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use hyper_util::rt::TokioIo;

use tokio::net::UnixStream;

use super::Cancel;
use crate::http::{
    HttpClient, HttpError,
    deadline::{FlushIo, ResponseDeadline},
};
use crate::plugin::upstreams::Endpoint;

pub(super) async fn copy_upgraded(
    client: hyper::upgrade::OnUpgrade,
    upstream: hyper::upgrade::OnUpgrade,
    cancel: Option<Cancel>,
) {
    let copy = async {
        match (client.await, upstream.await) {
            (Ok(client), Ok(upstream)) => {
                let (mut a, mut b) = (TokioIo::new(client), TokioIo::new(upstream));
                let _ = tokio::io::copy_bidirectional(&mut a, &mut b).await;
            }
            (c, u) => tracing::warn!(client = c.is_ok(), upstream = u.is_ok(), "协议升级失败"),
        }
    };
    if let Some(cancel) = cancel {
        tokio::select! { _ = copy => {}, _ = cancel.cancelled() => {} }
    } else {
        copy.await;
    }
}

pub(super) async fn send_upstream(
    http: &HttpClient,
    endpoint: &Endpoint,
    request: Request,
    limit: Option<Duration>,
) -> Result<hyper::Response<hyper::body::Incoming>, HttpError> {
    match endpoint {
        Endpoint::Tcp(_) => http.send_forwarded(request, limit).await,
        // unix 套接字每条请求一条连接，没有复用的连接可死。
        Endpoint::Unix(socket) => unix_send(socket, request, limit).await,
    }
}

/// 响应活着时保住连接：删掉它 hyper 会在响应流完之前就关连接，流式响应和协议升级会被切断。
#[derive(Clone)]
struct KeepAlive(
    #[allow(dead_code)]
    std::sync::Arc<std::sync::Mutex<hyper::client::conn::http1::SendRequest<Body>>>,
);

/// 经 unix 套接字发一个请求。连接只给这一个请求用；响应体读完、连接任务结束。
pub(super) async fn unix_send(
    socket: &std::path::Path,
    request: Request<Body>,
    limit: Option<Duration>,
) -> Result<hyper::Response<hyper::body::Incoming>, HttpError> {
    let stream = UnixStream::connect(socket).await.map_err(|e| {
        // 路径超过 sun_path 上限时 std 在连接前就报 InvalidInput；内核侧的 ENAMETOOLONG（Linux errno 36）一并认。
        let too_long = e.kind() == std::io::ErrorKind::InvalidInput || e.raw_os_error() == Some(36);
        HttpError::Connect(if too_long {
            format!(
                "unix 套接字的路径太长放不下（{}：{} 字节，上限 {} 字节）：把 WONTON_RELAY_DIR 换到短一点的目录",
                socket.display(),
                socket.as_os_str().len(),
                crate::plugin::host_relay::MAX_SOCKET_PATH
            )
        } else {
            format!("连不上 {}：{e}", socket.display())
        })
    })?;
    let io = FlushIo::new(TokioIo::new(stream));
    let (request, deadline) = match limit {
        Some(limit) => {
            let (request, deadline) = ResponseDeadline::unix(request, io.flushed.clone(), limit);
            (request, Some((deadline, limit)))
        }
        None => (request, None),
    };
    let (mut sender, connection) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| HttpError::Connect(e.to_string()))?;
    let connection = connection.with_upgrades();
    tokio::spawn(async move {
        if let Err(e) = connection.await {
            tracing::warn!(error = %e, "unix 上游连接结束");
        }
    });
    let sending = async {
        sender
            .send_request(request)
            .await
            .map_err(|e| HttpError::Connect(e.to_string()))
    };
    let mut response = match deadline {
        Some((deadline, limit)) => {
            deadline
                .wait(sending, HttpError::ResponseHeadersTimeout(limit))
                .await?
        }
        None => sending.await?,
    };
    response
        .extensions_mut()
        .insert(KeepAlive(std::sync::Arc::new(std::sync::Mutex::new(
            sender,
        ))));
    Ok(response)
}
