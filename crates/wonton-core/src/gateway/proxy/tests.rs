use axum::body::Body;
use axum::extract::Request;
use axum::response::Response;
use hyper::StatusCode;
use hyper::header::{self, HeaderMap, HeaderValue};
use hyper_util::rt::TokioIo;

use super::forward::forward;
use super::headers::{is_upgrade, strip_hop_by_hop};
use super::target::{Forwarded, Target};
use super::transport::unix_send;
use crate::http::{HttpClient, HttpError};
use crate::plugin::languages::Languages;
use crate::plugin::upstreams::Endpoint;

mod deadline_tests;
mod stale_tests;

#[tokio::test]
async fn upgrades_travel_over_the_unix_socket() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("web.sock");
    let upstream = tokio::net::UnixListener::bind(&path).unwrap();
    tokio::spawn(async move {
        let (stream, _) = upstream.accept().await.unwrap();
        let io = TokioIo::new(stream);
        let service =
            hyper::service::service_fn(|mut req: Request<hyper::body::Incoming>| async move {
                let mut response = Response::new(Body::empty());
                *response.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
                response
                    .headers_mut()
                    .insert(header::CONNECTION, HeaderValue::from_static("upgrade"));
                response
                    .headers_mut()
                    .insert(header::UPGRADE, HeaderValue::from_static("websocket"));
                tokio::spawn(async move {
                    let upgrade = hyper::upgrade::on(&mut req).await.unwrap();
                    let mut io = TokioIo::new(upgrade);
                    let mut frame = [0u8; 4];
                    io.read_exact(&mut frame).await.unwrap();
                    io.write_all(&frame).await.unwrap();
                });
                Ok::<_, std::convert::Infallible>(response)
            });
        let _ = hyper::server::conn::http1::Builder::new()
            .serve_connection(io, service)
            .with_upgrades()
            .await;
    });

    let endpoint = Endpoint::unix(path.clone());
    let gateway = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = gateway.local_addr().unwrap();
    tokio::spawn(async move {
        let (stream, _) = gateway.accept().await.unwrap();
        let io = TokioIo::new(stream);
        let service = hyper::service::service_fn(move |request: Request<hyper::body::Incoming>| {
            let endpoint = endpoint.clone();
            async move {
                Ok::<_, std::convert::Infallible>(
                    forward(
                        &HttpClient::new(),
                        Target {
                            endpoint: &endpoint,
                            name: "x",
                        },
                        request.map(Body::new),
                        Forwarded {
                            web_user: None,
                            client: None,
                            scheme: "http",
                            external_url: None,
                        },
                        &Languages::from_header(None),
                    )
                    .await,
                )
            }
        });
        let _ = hyper::server::conn::http1::Builder::new()
            .serve_connection(io, service)
            .with_upgrades()
            .await;
    });

    let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
    client
        .write_all(
            b"GET /ws HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\n\r\n",
        )
        .await
        .unwrap();
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        client.read_exact(&mut byte).await.unwrap();
        head.push(byte[0]);
    }
    assert!(
        head.starts_with(b"HTTP/1.1 101"),
        "{}",
        String::from_utf8_lossy(&head)
    );
    client.write_all(b"ping").await.unwrap();
    let mut frame = [0u8; 4];
    client.read_exact(&mut frame).await.unwrap();
    assert_eq!(&frame, b"ping");
}

#[tokio::test]
async fn forwards_over_a_unix_socket() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("web.sock");
    let listener = tokio::net::UnixListener::bind(&path).unwrap();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let io = TokioIo::new(stream);
        let service = hyper::service::service_fn(|_req| async {
            Ok::<_, std::convert::Infallible>(hyper::Response::new(Body::from("ok")))
        });
        let _ = hyper::server::conn::http1::Builder::new()
            .serve_connection(io, service)
            .await;
    });
    let endpoint = Endpoint::unix(path.clone());
    let request = Request::builder()
        .uri("/hello")
        .body(Body::empty())
        .unwrap();
    let forwarded = Forwarded {
        web_user: None,
        client: None,
        scheme: "http",
        external_url: None,
    };
    let response = forward(
        &HttpClient::new(),
        Target {
            endpoint: &endpoint,
            name: "x",
        },
        request,
        forwarded,
        &Languages::from_header(None),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(&body[..], b"ok");
}

/// 网页里的 `<audio>`（iOS 的 WebKit、Android 的 WebView）先发 `Range: bytes=0-1` 再按段取流，
/// 拿不到原样的 206 和 `Content-Range` 就放不了：请求头、状态和长度相关的响应头都不能改。
#[tokio::test]
async fn range_requests_and_partial_content_pass_through() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = Endpoint::Tcp(listener.local_addr().unwrap().to_string());
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let service =
            hyper::service::service_fn(|req: Request<hyper::body::Incoming>| async move {
                let range = req.headers().get(header::RANGE).cloned();
                let response = hyper::Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::ACCEPT_RANGES, "bytes")
                    .header(header::CONTENT_RANGE, "bytes 0-1/641262")
                    .header(header::CONTENT_TYPE, "audio/mpeg")
                    .header(
                        "x-range-seen",
                        range.unwrap_or(HeaderValue::from_static("-")),
                    )
                    .body(Body::from("ID"))
                    .unwrap();
                Ok::<_, std::convert::Infallible>(response)
            });
        let _ = hyper::server::conn::http1::Builder::new()
            .serve_connection(TokioIo::new(stream), service)
            .await;
    });
    let request = Request::builder()
        .uri("/rest/stream?id=1")
        .header(header::RANGE, "bytes=0-1")
        .body(Body::empty())
        .unwrap();
    let response = forward(
        &HttpClient::for_forwarding(),
        Target {
            endpoint: &endpoint,
            name: "x",
        },
        request,
        Forwarded {
            web_user: None,
            client: None,
            scheme: "http",
            external_url: None,
        },
        &Languages::from_header(None),
    )
    .await;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    let headers = response.headers();
    assert_eq!(headers["x-range-seen"], "bytes=0-1");
    assert_eq!(headers[header::CONTENT_RANGE], "bytes 0-1/641262");
    assert_eq!(headers[header::ACCEPT_RANGES], "bytes");
    assert_eq!(headers[header::CONTENT_LENGTH], "2");
    let body = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(&body[..], b"ID");
}

#[test]
fn hop_by_hop_headers_are_removed() {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONNECTION, "keep-alive, x-secret".parse().unwrap());
    headers.insert("x-secret", "1".parse().unwrap());
    headers.insert(header::TRANSFER_ENCODING, "chunked".parse().unwrap());
    headers.insert(header::ACCEPT, "*/*".parse().unwrap());
    strip_hop_by_hop(&mut headers, false);
    assert_eq!(headers.len(), 1);

    let mut ws = HeaderMap::new();
    ws.insert(header::CONNECTION, "keep-alive, Upgrade".parse().unwrap());
    ws.insert(header::UPGRADE, "websocket".parse().unwrap());
    assert!(is_upgrade(&ws));
    strip_hop_by_hop(&mut ws, true);
    assert_eq!(ws.get(header::CONNECTION).unwrap(), "upgrade");
    assert_eq!(ws.get(header::UPGRADE).unwrap(), "websocket");
}

#[tokio::test]
async fn connecting_to_an_over_long_socket_path_says_so() {
    let dir = tempfile::tempdir().unwrap();
    // 120 字符的一段保证路径超过 sun_path 上限，与临时目录本身的长短无关。
    let socket = dir.path().join("d".repeat(120)).join("relay/webui.sock");
    let request = Request::builder().uri("/").body(Body::empty()).unwrap();
    let error = unix_send(&socket, request, None).await.unwrap_err();
    let message = match error {
        HttpError::Connect(message) => message,
        other => panic!("{other:?}"),
    };
    assert!(message.contains("路径太长"), "{message}");
    assert!(message.contains("107"), "{message}");
    assert!(message.contains(&socket.display().to_string()), "{message}");
}
