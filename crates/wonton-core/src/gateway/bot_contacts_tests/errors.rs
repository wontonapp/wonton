//! 出错的分类：输入不合法回 400、对端连不上回 502，连不上和输入不合法都什么都不记。

use super::*;

#[tokio::test]
async fn bad_input_and_an_unreachable_peer_are_reported_by_category() {
    let home = home().await;
    let alice = home.device(Some("alice"));
    let path = wonton_protocol::bot_contacts_path(&bot("alice"));
    let (status, kind, _) = home
        .call(Some(alice), Method::POST, &path, json!({"user": "x"}))
        .await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::BAD_REQUEST, "invalid_user_id")
    );
    let (status, kind, body) = home
        .call(
            Some(alice),
            Method::POST,
            &path,
            json!({"user_id": "@hermes-bob:b.test", "kind": "bot"}),
        )
        .await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::BAD_GATEWAY, "peer_unreachable"),
        "{body}"
    );
    let (_, _, body) = home
        .call(Some(alice), Method::GET, &path, Value::Null)
        .await;
    assert_eq!(body, json!({"contacts": []}), "连不上时什么都没记下");
}

#[tokio::test]
async fn invalid_input_fails_the_call_and_leaves_no_apply() {
    let home = home().await;
    let alice = home.device(Some("alice"));
    let path = wonton_protocol::bot_contacts_path(&bot("alice"));
    let (status, kind, body) = home
        .call(
            Some(alice),
            Method::POST,
            &path,
            json!({"user_id": "@bad", "kind": "bot"}),
        )
        .await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::BAD_REQUEST, "invalid_user_id")
    );
    assert!(body.get("apply").is_none(), "{body}");
    let (_, _, list) = home
        .call(Some(alice), Method::GET, &path, Value::Null)
        .await;
    assert!(list.get("apply").is_none(), "{list}");
}
