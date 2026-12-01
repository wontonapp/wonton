//! 各行为子模块共用的夹具：等待上限、先连好的总线、按期限调用的服务、只接受连接不回答的插件。

use super::*;

/// 回归时测试要失败，不能卡住。
const WITHIN: Duration = Duration::from_secs(20);

pub(in crate::mcp) async fn within<T>(future: impl Future<Output = T>) -> T {
    tokio::time::timeout(WITHIN, future)
        .await
        .expect("到期了还没有结果")
}

/// 期限短到连握手也包进去的话，CI 负载一高就失败：先连好，再缩短。
pub(in crate::mcp) async fn connected(plugin: &Plugin) -> Upstreams {
    let mut upstreams = Upstreams::new();
    upstreams.tools(&plugin.server).await.unwrap();
    upstreams.set_tools_timeout(Duration::from_millis(50));
    upstreams
}

pub(in crate::mcp) fn limited(plugin: &Plugin, idle: Duration, total: Duration) -> McpServer {
    McpServer {
        tool_limits: ToolLimits { idle, total },
        ..plugin.server.clone()
    }
}

/// 只接受连接、从不回答的插件。
pub(in crate::mcp) async fn stuck_plugin() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut accepted = Vec::new();
        while let Ok((socket, _)) = listener.accept().await {
            accepted.push(socket);
        }
    });
    format!("http://{address}/mcp")
}
