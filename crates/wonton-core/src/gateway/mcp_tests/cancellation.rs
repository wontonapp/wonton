//! 工具调用的取消传到插件。

use std::sync::atomic::Ordering;
use std::time::Duration;

use rmcp::model::{CallToolRequest, CallToolRequestParams, ClientConfig, ClientRequest};
use rmcp::service::{PeerRequestOptions, RoleClient, RunningService};

use super::{Home, start};
use crate::plugin::Permission;

/// 让假插件一直不回答，再发一个只读调用，等它到了插件。
async fn hanging_call(
    home: &Home,
    agent: &RunningService<RoleClient, ClientConfig>,
) -> rmcp::service::RequestHandle<RoleClient> {
    home.notes.hang.store(true, Ordering::SeqCst);
    let request = CallToolRequestParams::new("app-example-notes__search");
    let handle = agent
        .peer()
        .send_request_with_option(
            ClientRequest::CallToolRequest(CallToolRequest::new(request)),
            PeerRequestOptions::no_options(),
        )
        .await
        .unwrap();
    // 第一次调用要连插件。
    tokio::time::sleep(Duration::from_millis(300)).await;
    handle
}

async fn plugin_told_to_cancel(home: &Home) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while home.notes.cancelled.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("插件没有收到取消");
}

/// 走真实的 handler：Agent 取消，取消传到插件（插件规范的“工具调用的期限”）。
#[tokio::test]
async fn an_agent_cancelling_a_call_reaches_the_plugin_through_the_handler() {
    let home = start(Some(vec![Permission::Tools])).await;
    let agent = home.legacy_agent().await;
    let handle = hanging_call(&home, &agent).await;
    handle.cancel(Some("不要了".to_owned())).await.unwrap();
    plugin_told_to_cancel(&home).await;
}

/// Agent 关闭会话也一样。
#[tokio::test]
async fn an_agent_closing_its_session_cancels_what_it_was_running() {
    let home = start(Some(vec![Permission::Tools])).await;
    let agent = home.legacy_agent().await;
    let handle = hanging_call(&home, &agent).await;
    agent.cancel().await.unwrap();
    plugin_told_to_cancel(&home).await;
    drop(handle);
}
