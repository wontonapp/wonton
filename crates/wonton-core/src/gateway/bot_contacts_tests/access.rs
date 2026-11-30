//! 谁能管哪个 Bot：没配对回 401、不是主人回 403、共享 Bot 只有主人能碰、Bot 记录不在回 404。

use super::*;

#[tokio::test]
async fn only_the_keepers_paired_device_manages_a_bots_contacts() {
    let home = home().await;
    let contacts = wonton_protocol::bot_contacts_path(&bot("alice"));
    let (status, kind, body) = home.call(None, Method::GET, &contacts, Value::Null).await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::UNAUTHORIZED, "unauthenticated")
    );
    assert_eq!(body["error"]["kind"], "unauthenticated");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|m| !m.is_empty())
    );

    let bob = home.device(Some("bob"));
    let (status, kind, _) = home
        .call(Some(bob), Method::GET, &contacts, Value::Null)
        .await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::FORBIDDEN, "not_keeper")
    );
    // 共享 Bot 只有主人管。
    let shared = wonton_protocol::bot_contacts_path(&bot("helper"));
    let (status, kind, _) = home
        .call(Some(bob), Method::GET, &shared, Value::Null)
        .await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::FORBIDDEN, "not_keeper")
    );
    let owner = home.device(None);
    let (status, _, body) = home
        .call(Some(owner), Method::GET, &shared, Value::Null)
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({"contacts": []}));

    let gone = wonton_protocol::bot_contacts_path(&bot("gone"));
    let (status, kind, _) = home
        .call(Some(owner), Method::GET, &gone, Value::Null)
        .await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::NOT_FOUND, "bot_not_found")
    );
}
