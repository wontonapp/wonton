//! 设备名单和服务器名单互不相通：各自 ALPN 只认自己那张名单。

use iroh::SecretKey;
use wonton_tunnel::ALPN as TUNNEL_ALPN;
use wonton_tunnel::federation::FEDERATION_ALPN;

use super::common::{assert_closed_unauthorized, lookup_from, pairings};
use super::peer::TestPeer;
use crate::support::{Timeouts, loopback_endpoint};

/// 设备名单的 ID 连不上联邦 ALPN，服务器名单的 ID 连不上隧道 ALPN：都以 403 关闭。
#[tokio::test]
async fn keeps_device_and_server_allowlists_separate() {
    let table = pairings();
    let a = TestPeer::start(SecretKey::generate(), lookup_from(&table)).await;
    // 配对过的设备连联邦 ALPN：联邦的名单里没有它，403。
    let device = loopback_endpoint(SecretKey::generate(), 0, Timeouts::Short).await;
    a.device_allowlist.allow(device.id());
    let conn = device
        .connect(a.addr.clone(), FEDERATION_ALPN)
        .await
        .unwrap();
    assert_closed_unauthorized(conn).await;
    // 配对过的服务器连隧道 ALPN：设备的名单里没有它，403。
    let server = loopback_endpoint(SecretKey::generate(), 0, Timeouts::Short).await;
    a.server_allowlist.allow(server.id());
    let conn = server.connect(a.addr.clone(), TUNNEL_ALPN).await.unwrap();
    assert_closed_unauthorized(conn).await;
}
