//! 内容变了（版本不变）时 revision 跟着变，重启恢复后仍是新值。

use std::sync::Arc;

use wonton_protocol::PluginState;

use super::super::super::fake_docker::FakeDocker;
use super::super::super::manifest::PluginId;
use super::super::manager::manager_with;
use super::common::*;

#[tokio::test]
async fn content_revision_changes_without_a_version_bump_and_survives_restore() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = Arc::new(manager_with(engine.clone(), &dir));
    let id = PluginId::parse("app.photos").unwrap();
    let original = photos(ICON);
    let original_digest = original.digest();
    m.install_package(original, &[], super::langs())
        .await
        .unwrap();
    let before = m.installed_plugin(&id, &english()).unwrap();
    assert_eq!(before.revision, original_digest);

    let updated = photos(&ICON.replace("#22aa66", "#aa2266"));
    let updated_digest = updated.digest();
    m.upgrade_upload(
        &id,
        updated,
        Vec::new(),
        Vec::new(),
        false,
        &[],
        &Default::default(),
        &super::langs(),
    )
    .await
    .unwrap();
    let after = m.installed_plugin(&id, &english()).unwrap();
    assert_eq!(after.version, before.version);
    assert_ne!(after.revision, before.revision);
    assert_eq!(after.revision, updated_digest);
    assert_eq!(m.installed(&english()).plugins[0].revision, after.revision);
    assert_eq!(
        m.installed_detail(&id, &english())
            .unwrap()
            .installed
            .unwrap()
            .revision,
        after.revision
    );

    drop(m);
    let restored = manager_with(engine, &dir);
    restored.restore().await.unwrap();
    let plugin = restored.installed_plugin(&id, &english()).unwrap();
    assert!(matches!(plugin.status, PluginState::Running { .. }));
    assert_eq!(plugin.revision, after.revision);
    assert_eq!(
        restored.installed(&english()).plugins[0].revision,
        after.revision
    );
    assert_eq!(
        restored
            .installed_detail(&id, &english())
            .unwrap()
            .installed
            .unwrap()
            .revision,
        after.revision
    );
}
