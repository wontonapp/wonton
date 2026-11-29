//! 设置文件权限：组可读时提示，保存后变 0600 就不再提示。

use super::*;

#[cfg(unix)]
#[tokio::test]
async fn a_group_readable_file_warns_but_a_0600_file_does_not() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("relays.json");
    std::fs::write(&path, r#"{"relays":[]}"#).unwrap();

    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let settings = RelaySettings::open(startup(vec![], None, Some(&path)))
        .await
        .unwrap();
    assert!(
        settings
            .snapshot()
            .warnings
            .iter()
            .any(|warning| warning.contains("权限"))
    );
    // 保存会把文件重写成 0600，那条权限警告要跟着消失。
    settings
        .save(RelaySettingsUpdate {
            n0: true,
            entries: Vec::new(),
        })
        .await
        .unwrap();
    assert!(
        !settings
            .snapshot()
            .warnings
            .iter()
            .any(|warning| warning.contains("权限")),
        "保存后文件已是 0600，权限警告还在"
    );
    assert_eq!(
        std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let settings = RelaySettings::open(startup(vec![], None, Some(&path)))
        .await
        .unwrap();
    assert!(
        !settings
            .snapshot()
            .warnings
            .iter()
            .any(|warning| warning.contains("权限"))
    );
}
