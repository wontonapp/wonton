//! 卸载后从证书列表摘掉标签。

use super::*;

#[tokio::test]
async fn uninstall_removes_label_from_crt_lists() {
    let rig = Rig::start(true, true, true).await;
    assert_eq!(rig.switch("lan", true).await.status, StatusCode::OK);
    assert_eq!(rig.switch("public", true).await.status, StatusCode::OK);
    rig.h
        .manager
        .uninstall(&rig.id, false, &Languages::default())
        .await
        .unwrap();
    assert!(!rig.crt_list("public").contains("client.home.example.test"));
    assert!(!rig.crt_list("lan").contains("client.lan.home.example.test"));
    assert!(rig.h.manager.record_for_test(&rig.id).is_none());
    assert_eq!(
        rig.h
            .manager
            .store()
            .retained_entry_labels()
            .unwrap()
            .get(rig.id.as_str())
            .map(String::as_str),
        Some("client")
    );
}
