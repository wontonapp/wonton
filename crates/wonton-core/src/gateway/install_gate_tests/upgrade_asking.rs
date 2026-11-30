//! `AskAdmin` 的升级也挂住等管理员，批准后升级完成返回 200。

use super::*;

#[tokio::test]
async fn an_ask_admin_upgrade_completes_after_the_administrator_approves() {
    let h = Harness::start(None).await;
    let device = invite_member(&h, "mia").await;
    install_as_owner(&h, "app.echo").await;
    let draft = wonton_protocol::RoleDraft {
        name: "要批的".into(),
        permissions: wonton_protocol::Permissions {
            install_apps: wonton_protocol::Gate::AskAdmin,
            ..wonton_protocol::Permissions::strictest()
        },
    };
    let role = h.roles.create(&draft).unwrap();
    h.members.set_role("mia", &role.id).unwrap();

    // 升级请求先发出去（挂住）：带一个暂存包的来源，走 UpgradeTo::Source。
    let package = crate::plugin::PluginPackage::parse(
        &echo_compose().replace("version: 0.1.0", "version: 0.2.0"),
        &Languages::default(),
    )
    .expect("echo 包能解析");
    let preview = h
        .manager
        .preview_upload(package, &Languages::default())
        .await
        .expect("上传预览成功");
    let staged = serde_json::json!({
        "source": preview.source,
        "digest": preview.digest,
        "grant": preview.permissions.iter().map(|p| p.permission.clone()).collect::<Vec<_>>(),
    })
    .to_string();
    let app = h.app.clone();
    let waiting = tokio::spawn(async move {
        let request = axum::http::Request::builder()
            .method(Method::POST)
            .uri("/_wonton/api/plugins/app.echo/upgrade")
            .header("host", format!("{CORE}:80"))
            .header("content-type", "application/json")
            .body(axum::body::Body::from(staged))
            .unwrap();
        let mut request = request;
        request.extensions_mut().insert(super::TunnelPeer(device));
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body_text = String::from_utf8_lossy(&body).into_owned();
        (status, body_text)
    });

    // 等管理员卡片出现，同意它。
    let mut card_id = None;
    for _ in 0..50 {
        let cards = send_as(
            &h.app,
            None,
            Method::GET,
            CORE,
            "/_wonton/api/confirmations",
            &[("authorization", super::family_tests::bearer().as_str())],
            "",
        )
        .await;
        let pending = cards.json()["confirmations"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if let Some(card) = pending.first() {
            card_id = Some(card["id"].as_str().unwrap().to_owned());
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let Some(id) = card_id else {
        panic!("管理员卡片没有出现");
    };
    let approve = send_as(
        &h.app,
        None,
        Method::POST,
        CORE,
        &format!("/_wonton/confirmations/{id}"),
        &[
            ("authorization", super::family_tests::bearer().as_str()),
            ("content-type", "application/json"),
        ],
        r#"{"answer": "approve"}"#,
    )
    .await;
    assert_eq!(approve.status, StatusCode::OK, "{}", approve.text());

    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
        .await
        .expect("升级请求在批准后返回")
        .unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    let result: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(result["plugin"]["id"], "app.echo");
}
