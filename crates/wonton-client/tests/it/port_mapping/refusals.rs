//! 服务器拒绝开端口时按原因显示，下次成功回到开着。

use super::*;

/// 服务器拒绝开端口时按原因显示，TCP 和 UDP 一样；下一次开成功就回到“开着”。
#[tokio::test]
async fn refusals_show_their_cause_until_the_next_open_succeeds() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = mapped(&home, dir.path()).await;
    for (refusal, state) in [
        (
            PortResolveError::PluginNotInstalled,
            PortMappingState::PluginNotInstalled,
        ),
        (
            PortResolveError::PortNotDeclared,
            PortMappingState::PortNotDeclared,
        ),
        (
            PortResolveError::PluginNotRunning,
            PortMappingState::PluginNotRunning,
        ),
        (
            PortResolveError::UpstreamUnavailable,
            PortMappingState::PluginUnreachable,
        ),
    ] {
        home.refuse(Some(refusal));
        let mut tcp = TcpStream::connect((Ipv4Addr::LOCALHOST, home.tcp))
            .await
            .unwrap();
        tcp.write_all(b"x").await.unwrap();
        app.mapping(state).await;
        home.refuse(None);
        assert_eq!(tcp_round_trip(home.tcp, b"again").await, b"again");
        app.mapping(PortMappingState::On).await;
    }
    home.refuse(Some(PortResolveError::PluginNotRunning));
    local_udp()
        .await
        .send_to(b"x", (Ipv4Addr::LOCALHOST, home.udp))
        .await
        .unwrap();
    app.mapping(PortMappingState::PluginNotRunning).await;
    home.refuse(None);
    assert_eq!(exchange(&local_udp().await, home.udp, b"udp").await, b"udp");
    app.mapping(PortMappingState::On).await;
}
