//! 列表和取消：没钉过也能列，取消后再取消是 not_found；只有 Bot 能钉、地址必须 https。

use super::*;

#[tokio::test]
async fn list_and_unpin_work_and_404_for_unknown_pages() {
    let (s, b, _fake) = bot("com.example.agent").await;
    s.call_as(
        &b.caller,
        "wonton__pin_page",
        pin_args("app.example.notes", "/one", "room"),
    )
    .await;
    let listed = s
        .call_as(&b.caller, "wonton__list_pinned_pages", json!({}))
        .await;
    assert!(!listed.is_error.unwrap_or(false));
    let text = listed.content[0].as_text().map(|t| t.text.clone()).unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["pins"].as_array().unwrap().len(), 1);
    assert_eq!(value["pins"][0]["name"], "看板");
    let removed = s
        .call_as(
            &b.caller,
            "wonton__unpin_page",
            pin_args("app.example.notes", "/one", "room"),
        )
        .await;
    assert!(!removed.is_error.unwrap_or(false));
    let again = s
        .call_as(
            &b.caller,
            "wonton__unpin_page",
            pin_args("app.example.notes", "/one", "room"),
        )
        .await;
    assert_eq!(
        again.meta.as_ref().unwrap().0["app.wonton/failure"],
        "not_found"
    );
}

#[tokio::test]
async fn a_bot_that_never_pinned_can_still_list() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let listed = s
        .call_as(&b.caller, "wonton__list_pinned_pages", json!({}))
        .await;
    assert!(!listed.is_error.unwrap_or(false));
    let text = listed.content[0].as_text().map(|t| t.text.clone()).unwrap();
    let value: Value = serde_json::from_str(&text).unwrap();
    assert!(value["pins"].as_array().unwrap().is_empty());
    assert_eq!(value["consents"][0]["main_consent"], false);
}

#[tokio::test]
async fn only_bots_can_pin_and_urls_must_be_https() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let plain = Caller::new(PluginId::parse("app.example.notes").unwrap(), None);
    let result = s
        .call_as(
            &plain,
            "wonton__pin_page",
            json!({"url": "https://example.com/"}),
        )
        .await;
    assert_eq!(
        result.meta.as_ref().unwrap().0["app.wonton/failure"],
        "invalid_input"
    );
    let insecure = s
        .call_as(
            &b.caller,
            "wonton__pin_page",
            json!({"url": "http://example.com/", "target": "room"}),
        )
        .await;
    assert_eq!(
        insecure.meta.as_ref().unwrap().0["app.wonton/failure"],
        "invalid_input"
    );
}
