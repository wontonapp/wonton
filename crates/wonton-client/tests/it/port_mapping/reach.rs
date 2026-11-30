//! 映射开的端口在本机同号可达插件。

use super::*;

#[tokio::test]
async fn a_mapped_tcp_port_reaches_the_plugin_on_the_same_number() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path());
    app.connect(&home);
    let off = app.mapping(PortMappingState::Off).await;
    assert!(!off.enabled);
    assert_eq!(
        off.ports,
        [
            MappedPort {
                port: home.tcp,
                protocol: PortProtocol::Tcp
            },
            MappedPort {
                port: home.udp,
                protocol: PortProtocol::Udp
            },
        ]
    );
    app.map(true);
    assert!(app.mapping(PortMappingState::On).await.enabled);
    assert_eq!(
        tcp_round_trip(home.tcp, b"hello plugin").await,
        b"hello plugin"
    );
}
