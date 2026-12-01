//! 工具列表的分页和时间上限：列不完就报错，不拆连接。

use super::*;

/// 工具列表只有时间限制的话，一个插件就能让核心用完内存：每个 Agent 都会并发地列所有插件。
#[tokio::test]
async fn a_tool_list_that_never_ends_is_cut_off() {
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let upstreams = Upstreams::new();
    for (lists, expected) in [
        (Lists::Endless, "超过 50 页"),
        (Lists::Heavy, "超过上限"),
        (Lists::SameCursor, "同一个 cursor"),
        (Lists::TooMany, "超过上限"),
    ] {
        *plugin.state.lists.lock().unwrap() = lists;
        let why = upstreams.tools(server).await.unwrap_err();
        assert!(why.contains(expected), "{why}");
        assert_eq!(upstreams.tools_problem(&server.id), Some(why));
    }
    *plugin.state.lists.lock().unwrap() = Lists::Empty;
    assert!(upstreams.tools(server).await.is_ok());
    assert_eq!(upstreams.tools_problem(&server.id), None);
    assert_eq!(
        plugin.initializes.load(Ordering::SeqCst),
        1,
        "插件的错，不拆连接"
    );
}
