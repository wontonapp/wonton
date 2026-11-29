use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::super::manifest::PluginId;
use super::*;

fn record(id: &str) -> InstalledRecord {
    InstalledRecord {
        lifecycle: Default::default(),
        lan_webui: false,
        relays: Vec::new(),
        firewalled: false,
        proxied: false,
        bundled: false,
        id: PluginId::parse(id).unwrap(),
        version: "1.0.0".into(),
        source: "services: {}".into(),
        files: [("config.yaml".to_owned(), b"a: \x01\xff".to_vec())].into(),
        granted_permissions: vec!["storage.share.photos:read".parse().unwrap()],
        enabled_permissions: Vec::new(),
        devices: Vec::new(),
        limits: Default::default(),
        oidc_client_secret: Some("s3cret".into()),
        installed_at: 1,
        entry_label: None,
        clients_entries: Default::default(),
        setup_done_ever: false,
        origin: None,
        written_by: None,
        ask_every_update: false,
        settings: Default::default(),
        settings_changed_ms: None,
        static_files: Default::default(),
        hosted: Vec::new(),
        gpu_vendor: None,
    }
}

fn readable(store: &Store) -> Vec<InstalledRecord> {
    let files = store.load_all().unwrap();
    files.into_iter().map(|f| f.record.unwrap()).collect()
}

#[test]
fn records_survive_reopen_and_are_private() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("plugins")).unwrap();
    let record = record("app.test");
    store.save(&record).unwrap();
    let reopened = Store::open(dir.path().join("plugins")).unwrap();
    assert_eq!(readable(&reopened), vec![record.clone()]);
    let mode = fs::metadata(reopened.path(&record.id))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    reopened.remove(&record.id).unwrap();
    reopened.remove(&record.id).unwrap();
    assert!(reopened.load_all().unwrap().is_empty());
}

#[test]
fn a_broken_record_is_reported_under_its_file_name_without_hiding_others() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let good = record("app.good");
    store.save(&good).unwrap();
    fs::write(dir.path().join("app.broken.json"), "{\"id\": ").unwrap();
    // 记录里的 ID 和文件名不符：按文件名报告，不能冒充另一个插件，否则卸载时删不掉这个文件。
    let other = serde_json::to_string(&record("app.other")).unwrap();
    fs::write(dir.path().join("app.renamed.json"), other).unwrap();
    // 文件名不是插件 ID：不是核心写的，跳过。
    fs::write(dir.path().join("notes.json"), "{}").unwrap();
    let files = store.load_all().unwrap();
    let ids: Vec<&str> = files.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["app.broken", "app.good", "app.renamed"]);
    assert!(matches!(files[0].record, Err(StoreError::Corrupt { .. })));
    assert_eq!(files[1].record.as_ref().unwrap(), &good);
    assert!(matches!(files[2].record, Err(StoreError::Corrupt { .. })));
}
