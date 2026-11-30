//! 各行为子模块共用：宿主网络的测试包、中继套接字的取法、`/proc/net/tcp` 的假行和监听。

use super::*;

pub(super) const HOST_WEBUI: &str =
    "  web:\n    image: nginx\n    network_mode: host\n    healthcheck: {test: ['CMD', 'true']}\n";

pub(super) fn host_webui(port: u16) -> String {
    package(
        HOST_WEBUI,
        &format!(
            "  webui: {{service: web, port: {port}, sso: none}}\n  permissions: [network.host]"
        ),
    )
}

/// `app-test` 的网页（或 MCP）中继套接字：路径按管理器的中继目录和哈希算，测试不写死。
pub(super) fn socket_of(m: &PluginManager, purpose: Purpose) -> PathBuf {
    let relay = HostRelay {
        purpose,
        service: match purpose {
            Purpose::Mcp => "mcp",
            _ => "web",
        }
        .to_owned(),
        port: 8123,
    };
    socket_path(&m.cfg.relay_dir, &Default::default(), "app-test", &relay)
}

/// `/proc/net/tcp` 的一行：只关心本地地址、端口和状态。
pub(super) fn proc_line(ip_hex: &str, port: u16, state: &str) -> String {
    format!(
        "   0: {ip_hex}:{port:04X} 00000000:0000 {state} 00000000:00000000 00:00000000 00000000     0        0 0 1 0000000000000000 100 0 0 10 0\n"
    )
}

pub(super) fn proc_header() -> String {
    "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n".to_owned()
}

/// 当前空着的回环端口：直连探测打的是宿主上的这个端口，测试结果不受本机其他服务影响。
pub(super) fn free_port() -> u16 {
    wonton_tunnel::test_support::unused_port()
}

/// 在 `path` 上回 200，直到进程结束。
pub(super) fn serve(path: &Path) {
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    let listener = UnixListener::bind(path).unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let io = hyper_util::rt::TokioIo::new(stream);
                let service = hyper::service::service_fn(|_req| async {
                    Ok::<_, std::convert::Infallible>(hyper::Response::new(axum::body::Body::from(
                        "ok",
                    )))
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(io, service)
                    .await;
            });
        }
    });
}
