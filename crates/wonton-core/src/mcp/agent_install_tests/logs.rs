//! plugin_status 的 logs 只给写它的 Bot 看。

use super::*;

/// plugin_status：写它的 Bot 看得到 logs，别的 Bot 看不到。
#[tokio::test]
async fn logs_are_only_for_the_bot_that_wrote_it() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);
    b.installed_with_answer("hello", 1, Answer::Approve).await;
    let id = PluginId::parse("app.agent.hello").unwrap();
    let _ = id;

    let writer_status =
        b.s.call("wonton__plugin_status", json!({"id": "app.agent.hello"}))
            .await;
    let value: Value = serde_json::from_str(&text(&writer_status)).unwrap();
    assert!(value["logs"].is_array(), "{value}");

    let other = b.other();
    let request = rmcp::model::CallToolRequestParams::new("wonton__plugin_status".to_owned())
        .with_arguments(
            json!({"id": "app.agent.hello"})
                .as_object()
                .cloned()
                .unwrap_or_default(),
        );
    let other_status = b.s.bus.call(&other, request, std::future::pending()).await;
    let value: Value = serde_json::from_str(&text(&other_status)).unwrap();
    assert!(value["logs"].is_null(), "{value}");
}
