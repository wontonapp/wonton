//! 同意之后应用结果随回复带出、之后查还在；应用失败照样留下记录并说明原因。

use super::*;

/// 同机两个 Helper Bot 先互发请求，返回 Bob 这一侧的 Bot 和同意地址。
async fn pending_approval(home: &Home) -> (iroh::EndpointId, String) {
    let alice = home.device(Some("alice"));
    let path = wonton_protocol::bot_contacts_path(&bot("alice"));
    let (status, _, body) = home
        .call(
            Some(alice),
            Method::POST,
            &path,
            json!({"user_id": "@hermes-bob:test", "kind": "bot"}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let bob = home.device(Some("bob"));
    let approve =
        wonton_protocol::bot_contact_approve_path(&bot("bob"), &encoded("@hermes-alice:test"));
    (bob, approve)
}

#[tokio::test]
async fn the_apply_result_rides_the_response_and_later_lists() {
    let home = home().await;
    let (bob, approve) = pending_approval(&home).await;
    let (status, _, body) = home
        .call(Some(bob), Method::POST, &approve, Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["contacts"][0]["state"], "active");
    assert_eq!(body["apply"], json!({"state": "applied"}));

    let (_, _, list) = home
        .call(
            Some(bob),
            Method::GET,
            &wonton_protocol::bot_contacts_path(&bot("bob")),
            Value::Null,
        )
        .await;
    assert_eq!(
        list["apply"],
        json!({"state": "applied"}),
        "再查还是这个结果"
    );
}

#[tokio::test]
async fn a_failed_apply_keeps_the_contact_and_says_why() {
    let home = home().await;
    let (bob, approve) = pending_approval(&home).await;
    home.effects.fail(
        "bob",
        ContactApply::Failed {
            reason: ContactApplyFailure::PluginNotReady,
            detail: "插件停着".into(),
        },
    );
    let (status, _, body) = home
        .call(Some(bob), Method::POST, &approve, Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["contacts"][0]["state"], "active", "记录照样成立");
    assert_eq!(
        body["apply"],
        json!({"state": "failed", "reason": "plugin_not_ready", "detail": "插件停着"})
    );
    let (status, _, list) = home
        .call(
            Some(bob),
            Method::GET,
            &wonton_protocol::bot_contacts_path(&bot("bob")),
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["apply"]["reason"], "plugin_not_ready");
}
