//! 安装时和以后打开网页的局域网端口。

use super::*;

#[tokio::test]
async fn the_choice_on_the_confirmation_page_reaches_the_core() {
    let rig = Rig::new().await;
    rig.connected().await;
    let mut shown = preview("app.photos");
    shown.lan_webui = Some(LanWebuiOffer {
        ports: Vec::new(),
        risk: "风险".to_owned(),
        enabled: true,
        client: None,
        client_problem: None,
    });
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::InstallPlugin {
                preview: shown,
                secrets: Default::default(),
                settings: Default::default(),
            },
        })
        .unwrap();
    let path = "/_wonton/api/plugins";
    let deadline = Instant::now() + WAIT;
    while rig.core.seen(&Method::POST, path).is_empty() {
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let body: serde_json::Value =
        serde_json::from_str(&rig.core.seen(&Method::POST, path)[0].body).unwrap();
    assert_eq!(body["lan_webui"], true);
}

#[tokio::test]
async fn a_refused_toggle_reports_the_reason_of_the_core() {
    let rig = Rig::new().await;
    rig.connected().await;
    let path = "/_wonton/api/plugins/app.photos/lan-webui";
    rig.core.answer(
        Method::PUT,
        path,
        core_error(409, "lan_unavailable", "局域网地址选不出来"),
    );
    let result = rig.app.set_lan_webui("app.photos".to_owned(), true).await;
    assert!(
        matches!(result, Err(CoreError::NotReady { reason }) if reason == "局域网地址选不出来")
    );
    let seen = &rig.core.seen(&Method::PUT, path)[0];
    assert_eq!(seen.body, r#"{"enabled":true}"#);
}
