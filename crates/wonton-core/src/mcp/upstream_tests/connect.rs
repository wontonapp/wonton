//! 连不上、握手和卡死的插件：调用没送到就算失败，数字 id 回成字符串也接受，卡住的握手只耽误自己。

use super::*;

/// 插件重启了，缓存的连接还没发现：请求没到插件，算失败，不算不确定，Agent 可以再试。
#[tokio::test]
async fn a_call_that_cannot_even_connect_is_not_sent_rather_than_uncertain() {
    let plugin = plugin("application/json").await;
    let upstreams = Upstreams::new();
    upstreams.tools(&plugin.server).await.unwrap();
    let server = plugin.stop().await;
    let called =
        within(upstreams.call(&server, "tool", NO_ARGUMENTS, std::future::pending())).await;
    assert!(matches!(called, Err(CallError::NotSent(_))), "{called:?}");
}

/// 有的服务把数字 id 回成字符串：rmcp 接受，总线也要接受，否则握手就失败。
#[tokio::test]
async fn an_id_that_comes_back_as_a_string_still_answers() {
    let plugin = plugin("application/json").await;
    plugin.state.string_ids.store(true, Ordering::SeqCst);
    let upstreams = Upstreams::new();
    upstreams.tools(&plugin.server).await.unwrap();
    assert!(
        upstreams
            .read_resource(&plugin.server, "x://ok", 64)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn a_stuck_plugin_holds_up_nobody_and_times_out() {
    let upstreams = Upstreams::with_limits(1 << 20, Duration::from_secs(2));
    let stuck = McpServer {
        id: PluginId::parse("app.example.stuck").unwrap(),
        title: Default::default(),
        url: stuck_plugin().await,
        socket: None,
        headers: Default::default(),
        tool_limits: Default::default(),
        tools: None,
    };
    let fine = server_at(serve_notes(Notes::default()).await);
    let stuck_read = upstreams.read_resource(&stuck, "x://a", 64);
    let fine_read = async {
        tokio::task::yield_now().await;
        tokio::time::timeout(
            Duration::from_secs(1),
            upstreams.read_resource(&fine, "notes://text", 64),
        )
        .await
        .expect("别的插件卡在握手上，不该挡住这个插件")
    };
    let (stuck_result, fine_result) = tokio::join!(stuck_read, fine_read);
    assert!(fine_result.is_ok(), "{fine_result:?}");
    assert!(
        matches!(stuck_result, Err(ReadError::Unreachable(_))),
        "{stuck_result:?}"
    );
}
