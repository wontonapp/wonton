//! 钉进自己房间不问；重钉改标题和关注；用户页面名额把房间面板算进去。

use super::*;

#[tokio::test]
async fn a_bot_pins_into_its_own_room_without_asking() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let result = s
        .call_as(
            &b.caller,
            "wonton__pin_page",
            pin_args("app.example.notes", "/one", "room"),
        )
        .await;
    assert!(!result.is_error.unwrap_or(false), "{result:?}");
    assert!(
        s.bus.plugins.store().pins().load(&b.id).unwrap().bots["hermes"]
            .pins
            .iter()
            .any(|pin| pin.scope
                == PanelScope::Room {
                    room_id: b.room.clone()
                })
    );
    // 自己的房间不问，没有卡片。
    assert!(s.cards.posted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn re_pinning_updates_title_and_attention() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let first = s
        .call_as(
            &b.caller,
            "wonton__pin_page",
            pin_args("app.example.notes", "/one", "room"),
        )
        .await;
    assert!(!first.is_error.unwrap_or(false));
    let id = {
        let record = s.bus.plugins.store().pins().load(&b.id).unwrap();
        record.bots["hermes"].pins[0].id.clone()
    };
    let second = s
        .call_as(
            &b.caller,
            "wonton__pin_page",
            json!({"plugin": "app.example.notes", "path": "/one", "target": "room",
                   "title": "今天", "attention": true}),
        )
        .await;
    assert!(!second.is_error.unwrap_or(false));
    let record = s.bus.plugins.store().pins().load(&b.id).unwrap();
    let pins = &record.bots["hermes"].pins;
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].id, id);
    assert_eq!(pins[0].title, "今天");
    assert!(pins[0].attention);
}

#[tokio::test]
async fn the_user_page_limit_counts_the_room_panel() {
    let (s, b, fake) = bot("com.example.agent").await;
    let pages: Vec<Value> = (0..5)
        .map(|i| json!({"tab": {"type": "url", "url": format!("https://example.com/{i}")}}))
        .collect();
    fake.state().room_account_data.insert(
        (
            "@owner:test".into(),
            b.room.clone(),
            "app.wonton.room_panel".into(),
        ),
        json!({"pages": pages}),
    );
    let full = s
        .call_as(
            &b.caller,
            "wonton__pin_page",
            pin_args("app.example.notes", "/one", "room"),
        )
        .await;
    assert_eq!(
        full.meta.as_ref().unwrap().0["app.wonton/failure"],
        "panel_full"
    );
    fake.state().room_account_data.insert(
        (
            "@owner:test".into(),
            b.room.clone(),
            "app.wonton.room_panel".into(),
        ),
        json!({"pages": pages[..4]}),
    );
    let open = s
        .call_as(
            &b.caller,
            "wonton__pin_page",
            pin_args("app.example.notes", "/one", "room"),
        )
        .await;
    assert!(!open.is_error.unwrap_or(false), "{open:?}");
}
