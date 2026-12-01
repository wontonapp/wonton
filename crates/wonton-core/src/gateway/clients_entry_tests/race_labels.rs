//! 标签解析：未知标签缓存到记录变化，重复标签不挑一个插件，记录读不出或损坏不算未知标签。

use super::*;

#[tokio::test]
async fn unknown_label_is_cached_until_records_change() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", false, true);
    let absent = home.host("absent");
    assert_eq!(
        home.get(&absent, "/", &entry_public()).await.status,
        StatusCode::MISDIRECTED_REQUEST
    );
    let mut record = home.manager.record_for_test(&entry_id()).unwrap();
    record.entry_label = Some("absent".into());
    home.manager.store().save(&record).unwrap();
    assert_eq!(
        home.get(&absent, "/", &entry_public()).await.status,
        StatusCode::MISDIRECTED_REQUEST
    );
    home.manager
        .clients_entry_for_test(&entry_id(), "absent", false, true);
    assert_eq!(
        home.get(&absent, "/", &entry_public()).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn duplicate_labels_never_choose_one_plugin() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "same", false, true);
    home.register(HOOK_APP, "same", false, true);
    let reply = home
        .get(&home.host("same"), "/webhook", &entry_public())
        .await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.error_kind(), Some("plugin_unavailable"));
    assert!(home.upstream_hits().is_empty());
}

#[tokio::test]
async fn unreadable_and_corrupt_records_are_not_unknown_labels() {
    for directory_error in [false, true] {
        let home = Home::start().await;
        home.register(ENTRY_APP, "entryapp", false, true);
        let records = home._harness.data_dir.join("plugins");
        if directory_error {
            std::fs::rename(&records, home._harness.data_dir.join("saved-plugins")).unwrap();
            std::fs::write(&records, b"not a directory").unwrap();
        } else {
            std::fs::write(records.join(format!("{}.json", entry_id())), b"{broken").unwrap();
        }
        home.manager.serving_for_test(&entry_id(), &["app"]);
        let reply = home.get(&home.host("entryapp"), "/", &entry_public()).await;
        assert_eq!(
            reply.status,
            StatusCode::SERVICE_UNAVAILABLE,
            "directory_error={directory_error}"
        );
        assert_eq!(reply.error_kind(), Some("plugin_unavailable"));
        assert!(home.upstream_hits().is_empty());
    }
}
