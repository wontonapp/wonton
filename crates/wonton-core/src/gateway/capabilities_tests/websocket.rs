//! WebSocket 升级保留通过鉴权的身份，帧双向透传。

use super::*;

#[tokio::test]
async fn capability_websocket_upgrades_keep_authenticated_identity_and_exchange_frames() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let endpoint = websocket_provider().await;
    let h = Harness::start(None).await;
    register(&h, "torrent_client", "  requires: [torrent_client]");
    source(&h);
    let bot = caller_bot(&h);
    h.manager.capability_bot_route_for_test(
        &bot,
        "torrent_client",
        &provider(),
        None,
        Endpoint::Tcp(endpoint),
    );
    tokio::time::timeout(WAIT, async {
        let mut socket = tokio::net::TcpStream::connect(h.addr).await.unwrap();
        socket
            .write_all(
                b"GET /socket?channel=a%2Fb HTTP/1.1\r\nHost: torrent_client.wonton.internal\r\n\
                  Connection: Upgrade, X-Wonton-Plugin, X-Wonton-Bot\r\nUpgrade: websocket\r\n\
                  Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
                  X-Wonton-Bot: default\r\nX-Wonton-Plugin: app.spoofed\r\nAuthorization: Bearer consumer-key\r\n\r\n",
            )
            .await
            .unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(socket.read_u8().await.unwrap());
        }
        assert!(
            head.starts_with(b"HTTP/1.1 101"),
            "{}",
            String::from_utf8_lossy(&head)
        );
        socket
            .write_all(&[0x81, 0x82, 1, 2, 3, 4, b'i', b'k'])
            .await
            .unwrap();
        let mut frame = [0; 10];
        socket.read_exact(&mut frame).await.unwrap();
        assert_eq!(&frame, b"\x81\x08accepted");
    })
    .await
    .unwrap();
}
