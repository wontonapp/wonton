//! 主面板第一次钉要问、只问一次；拒了不存；调用被取消照样问、答了就钉。

use super::*;

#[tokio::test]
async fn the_first_main_pin_asks_once() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let mut call = s.spawn_as(
        &b.caller,
        "wonton__pin_page",
        pin_args("app.example.notes", "/one", "main"),
    );
    let card = wait_for_card(&s, &mut call).await;
    s.bus
        .confirmations()
        .answer(&card, Answer::Approve, None)
        .unwrap();
    let result = call.await.unwrap();
    assert!(!result.is_error.unwrap_or(false), "{result:?}");
    let record = s.bus.plugins.store().pins().load(&b.id).unwrap();
    assert!(record.bots["hermes"].main_consent);
    assert_eq!(record.bots["hermes"].pins.len(), 1);

    let again = s
        .call_as(
            &b.caller,
            "wonton__pin_page",
            pin_args("app.example.notes", "/two", "main"),
        )
        .await;
    assert!(!again.is_error.unwrap_or(false));
    assert_eq!(posted(&s), 1, "第二次不再问");
}

#[tokio::test]
async fn a_refused_main_pin_is_not_stored() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let mut call = s.spawn_as(
        &b.caller,
        "wonton__pin_page",
        pin_args("app.example.notes", "/one", "main"),
    );
    let card = wait_for_card(&s, &mut call).await;
    s.bus
        .confirmations()
        .answer(&card, Answer::Reject, None)
        .unwrap();
    let result = call.await.unwrap();
    assert_eq!(
        result.meta.as_ref().unwrap().0["app.wonton/failure"],
        "owner_rejected"
    );
    assert!(
        s.bus.plugins.store().pins().load(&b.id).unwrap().bots["hermes"]
            .pins
            .is_empty()
    );
    assert!(!s.bus.plugins.store().pins().load(&b.id).unwrap().bots["hermes"].main_consent);
}

#[tokio::test]
async fn cancelling_the_pin_call_still_asks_and_pins() {
    let (s, b, _fake) = bot("com.example.agent").await;
    let handle = s.spawn_as(
        &b.caller,
        "wonton__pin_page",
        pin_args("app.example.notes", "/one", "main"),
    );
    let card = wait_card(&s).await;
    handle.abort();
    s.bus
        .confirmations()
        .answer(&card, Answer::Approve, None)
        .unwrap();
    for _ in 0..200 {
        if s.bus.plugins.store().pins().load(&b.id).unwrap().bots["hermes"].main_consent {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("取消后没有接着钉上");
}
