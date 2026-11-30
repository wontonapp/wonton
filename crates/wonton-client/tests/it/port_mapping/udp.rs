//! UDP 流向按本地来源分开，大包拆分、超大的丢掉并计数。

use super::*;

#[tokio::test]
async fn each_local_udp_source_gets_its_own_flow() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = mapped(&home, dir.path()).await;
    let (video, audio) = (local_udp().await, local_udp().await);
    assert_eq!(exchange(&video, home.udp, b"video").await, b"video");
    assert_eq!(exchange(&audio, home.udp, b"audio").await, b"audio");
    assert_eq!(exchange(&video, home.udp, b"video 2").await, b"video 2");
    let view = app.home(|view| view.details.udp_flows.len() == 2).await;
    let mut flows = view.details.udp_flows;
    flows.sort_by_key(|flow| flow.sent_packets);
    assert!(
        flows
            .iter()
            .all(|f| f.plugin_id == PLUGIN && f.port == home.udp)
    );
    assert_ne!(flows[0].flow_id, flows[1].flow_id);
    assert_eq!(
        flows
            .iter()
            .map(|f| (f.sent_packets, f.received_packets))
            .collect::<Vec<_>>(),
        [(1, 1), (2, 2)]
    );
    assert!(flows.iter().all(|f| f.buffer_evicted_drops.is_none()));
    assert_eq!(view.details.udp_buffer_evicted_datagrams, Some(0));
}

/// 2000 字节超过回环路径上的 `max_datagram_size()`，两个方向都拆两片；5000 字节放不进两片，丢掉并计数。
#[tokio::test]
async fn large_packets_are_split_and_oversized_ones_are_counted() {
    let home = MapHome::start().await;
    let dir = tempfile::tempdir().unwrap();
    let app = mapped(&home, dir.path()).await;
    let socket = local_udp().await;
    let large: Vec<u8> = (0..2000u32).map(|i| (i % 251) as u8).collect();
    assert_eq!(exchange(&socket, home.udp, &large).await, large);
    socket
        .send_to(&vec![0u8; 5000], (Ipv4Addr::LOCALHOST, home.udp))
        .await
        .unwrap();
    assert_eq!(exchange(&socket, home.udp, b"after").await, b"after");
    let view = app
        .home(|view| {
            view.details
                .udp_flows
                .iter()
                .any(|f| f.oversized_drops == 1)
        })
        .await;
    let flow = &view.details.udp_flows[0];
    assert_eq!((flow.sent_packets, flow.received_packets), (2, 2));
}
