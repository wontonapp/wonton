//! 主人身份和旧插件调用者仍走主人自己的确认卡。

use super::*;

#[tokio::test]
async fn shared_owner_and_legacy_plugin_callers_preserve_owner_confirmations() {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    journal(&s).await;
    let shared = Caller::for_bot(
        s.caller.id.clone(),
        None,
        "shared".into(),
        BotKeeper::Household,
    );
    for caller in [s.caller.clone(), shared, keeper("owner")] {
        let call = s.spawn_as(&caller, UNINSTALL, json!({"id": JOURNAL}));
        let pending = card(&s.bus, None).await;
        assert_eq!(pending.audience, CardAudience::Keeper);
        assert_eq!(
            s.bus
                .confirmations()
                .may_answer(&pending.id, Some("someone")),
            Some(false)
        );
        s.answer(&pending.id, Answer::Reject).unwrap();
        assert_eq!(failure_kind(&call.await.unwrap()), Some("owner_rejected"));
        assert!(has_journal(&s));
    }
}
