//! `AskAdmin` 的安装挂住等管理员：卡片发给所有管理员，拒绝就 403 permission_required。

use super::*;

/// AskAdmin：请求挂住，卡片出现在管理员设备上；同意后安装完成、请求返回 201。
#[tokio::test]
async fn an_ask_admin_install_waits_for_an_administrator() {
    let h = Harness::start(None).await;
    let device = invite_member(&h, "mia").await;
    // 主人开一张“管理员”卡的角色之外，直接把 mia 换成 AskAdmin 的角色。
    let draft = wonton_protocol::RoleDraft {
        name: "要批的".into(),
        permissions: wonton_protocol::Permissions {
            install_apps: wonton_protocol::Gate::AskAdmin,
            ..wonton_protocol::Permissions::strictest()
        },
    };
    let role = h.roles.create(&draft).unwrap();
    h.members.set_role("mia", &role.id).unwrap();

    // 挂住的安装请求（mia 的设备身份）：先暂存一个真包，预览给什么请求就带什么。
    let package = crate::plugin::PluginPackage::parse(&echo_compose(), &Languages::default())
        .expect("echo 包能解析");
    let preview = h
        .manager
        .preview_upload(package, &Languages::default())
        .await
        .expect("上传预览成功");
    let staged = serde_json::json!({
        "source": preview.source,
        "digest": preview.digest,
        "plan": preview.plan,
        "grant": preview
            .permissions
            .iter()
            .map(|p| p.permission.clone())
            .collect::<Vec<_>>(),
    })
    .to_string();
    let app = h.app.clone();
    let waiting = tokio::spawn(async move {
        let request = axum::http::Request::builder()
            .method(Method::POST)
            .uri("/_wonton/api/plugins")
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

    // 管理员（主人的设备：主人在管理员集合里）等卡片出现。
    let mut confirmations = Vec::new();
    for _ in 0..50 {
        let owner_cards = send_as(
            &h.app,
            None,
            Method::GET,
            CORE,
            "/_wonton/api/confirmations",
            &[("authorization", super::family_tests::bearer().as_str())],
            "",
        )
        .await;
        confirmations = owner_cards.json()["confirmations"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !confirmations.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(confirmations.len(), 1, "卡片没有出现");
    assert_eq!(confirmations[0]["audience"], "admins");
    assert_eq!(confirmations[0]["plugin_id"], "app.echo");

    // 拒绝：安装请求拿到 403 permission_required。
    let id = confirmations[0]["id"].as_str().unwrap().to_owned();
    let deny = send_as(
        &h.app,
        None,
        Method::POST,
        CORE,
        &format!("/_wonton/confirmations/{id}"),
        &[
            ("authorization", super::family_tests::bearer().as_str()),
            ("content-type", "application/json"),
        ],
        r#"{"answer": "reject"}"#,
    )
    .await;
    assert_eq!(deny.status, StatusCode::OK, "{}", deny.text());

    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
        .await
        .expect("安装请求在卡片处理后返回")
        .unwrap();
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["error"]["kind"],
        "permission_required"
    );
}
