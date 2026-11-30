//! 发联系人请求：推给对方的管家人、落在他的“等你确认”里，同意后从列表消失。

use super::*;

#[tokio::test]
async fn a_request_waits_in_the_other_keepers_confirmation_list() {
    let home = home().await;
    let alice = home.device(Some("alice"));
    let bob = home.device(Some("bob"));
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
    assert_eq!(body["contacts"][0]["state"], "pending");
    assert_eq!(*home.effects.pushed.lock().unwrap(), ["bob"]);

    let (status, _, list) = home
        .call(
            Some(bob),
            Method::GET,
            "/_wonton/api/confirmations",
            Value::Null,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{list}");
    let request = &list["contact_requests"][0];
    assert_eq!(request["bot"]["bot"], "bob");
    assert_eq!(request["contact"]["user_id"], "@hermes-alice:test");
    assert_eq!(request["contact"]["keeper_display_name"], "ALICE");
    assert_eq!(request["contact"]["state"], "incoming");

    let approve =
        wonton_protocol::bot_contact_approve_path(&bot("bob"), &encoded("@hermes-alice:test"));
    let (status, _, body) = home
        .call(Some(bob), Method::POST, &approve, Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["contacts"][0]["state"], "active");
    let (_, _, list) = home
        .call(
            Some(bob),
            Method::GET,
            "/_wonton/api/confirmations",
            Value::Null,
        )
        .await;
    assert_eq!(list["contact_requests"], json!([]));
    let (status, kind, _) = home
        .call(Some(bob), Method::POST, &approve, Value::Null)
        .await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::NOT_FOUND, "contact_not_found")
    );
}
