//! `Deny` 角色的家人装卸都被 403 permission_required 挡下。

use super::*;

#[tokio::test]
async fn a_deny_role_member_cannot_install_or_uninstall() {
    let h = Harness::start(None).await;
    let device = invite_member(&h, "mia").await;
    install_as_owner(&h, "app.echo").await;

    let install = send_as(
        &h.app,
        Some(device),
        Method::POST,
        CORE,
        "/_wonton/api/plugins",
        &[("content-type", "application/json")],
        r#"{"source": "github:o/r", "digest": "sha256:aa", "plan": "p", "grant": []}"#,
    )
    .await;
    assert_eq!(install.status, StatusCode::FORBIDDEN, "{}", install.text());
    assert_eq!(install.error_kind(), Some("permission_required"));
    assert_eq!(install.json()["missing"], "install_apps");

    let uninstall = send_as(
        &h.app,
        Some(device),
        Method::DELETE,
        CORE,
        "/_wonton/api/plugins/app.echo",
        &[],
        "",
    )
    .await;
    assert_eq!(uninstall.status, StatusCode::FORBIDDEN);
    assert_eq!(uninstall.error_kind(), Some("permission_required"));
    assert_eq!(uninstall.json()["missing"], "install_apps");
}
