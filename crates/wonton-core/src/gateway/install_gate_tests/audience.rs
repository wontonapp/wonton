//! 主人按角色设开放范围（audience），家人的列表跟着变；All 角色删不掉、未知角色先拒；接口只给主人。

use super::*;

/// 主人在 audience 接口上给另一个角色打开这个应用：那台设备重连就能看到。
#[tokio::test]
async fn the_owner_sets_a_plugin_audience_and_roles_follow() {
    let h = Harness::start(None).await;
    let device = invite_member(&h, "mia").await;
    install_as_owner(&h, "app.whoami").await;

    // 朋友角色本来就看不到 app.whoami。
    let before = send_as(
        &h.app,
        Some(device),
        Method::GET,
        CORE,
        "/_wonton/api/plugins",
        &[],
        "",
    )
    .await;
    let ids: Vec<String> = before.json()["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|plugin| plugin["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(!ids.contains(&"app.whoami".to_owned()), "{}", before.text());

    // 主人把开放范围设为朋友角色。
    let put = send_as(
        &h.app,
        None,
        Method::PUT,
        CORE,
        "/_wonton/api/plugins/app.whoami/audience",
        &[
            ("authorization", super::family_tests::bearer().as_str()),
            ("content-type", "application/json"),
        ],
        r#"{"role_ids": ["friend"]}"#,
    )
    .await;
    assert_eq!(put.status, StatusCode::OK, "{}", put.text());
    // All 角色自动在开放范围里，朋友是这次显式加上的。
    assert_eq!(put.json()["role_ids"], json!(["admin", "friend"]));

    // 家人的设备再读列表：有了。
    let after = send_as(
        &h.app,
        Some(device),
        Method::GET,
        CORE,
        "/_wonton/api/plugins",
        &[],
        "",
    )
    .await;
    let ids: Vec<String> = after.json()["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|plugin| plugin["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(ids.contains(&"app.whoami".to_owned()), "{}", after.text());
}

/// All 角色永远在 audience 里，删不掉；不认识的 ID 先拒绝、不写任何东西。
#[tokio::test]
async fn the_all_role_stays_in_the_audience_and_unknown_ids_are_refused() {
    let h = Harness::start(None).await;
    install_as_owner(&h, "app.whoami").await;

    // admin 模板的 open_apps 是 All：audience 里自动存在。
    let get = send_as(
        &h.app,
        None,
        Method::GET,
        CORE,
        "/_wonton/api/plugins/app.whoami/audience",
        &[("authorization", super::family_tests::bearer().as_str())],
        "",
    )
    .await;
    assert_eq!(get.status, StatusCode::OK, "{}", get.text());
    assert!(
        get.json()["role_ids"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == "admin")
    );

    // 试图把 admin 从 audience 里删掉：admin 模板的 open_apps 还是 All，写进去的结果不变。
    let put = send_as(
        &h.app,
        None,
        Method::PUT,
        CORE,
        "/_wonton/api/plugins/app.whoami/audience",
        &[
            ("authorization", super::family_tests::bearer().as_str()),
            ("content-type", "application/json"),
        ],
        r#"{"role_ids": ["friend"]}"#,
    )
    .await;
    assert_eq!(put.status, StatusCode::OK, "{}", put.text());
    assert!(
        put.json()["role_ids"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == "admin"),
        "{}",
        put.text()
    );

    // 不认识的 ID：先校验再写，请求 404 且 friend 没被写进去。
    let unknown = send_as(
        &h.app,
        None,
        Method::PUT,
        CORE,
        "/_wonton/api/plugins/app.whoami/audience",
        &[
            ("authorization", super::family_tests::bearer().as_str()),
            ("content-type", "application/json"),
        ],
        r#"{"role_ids": ["nobody"]}"#,
    )
    .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND, "{}", unknown.text());
    // 404 的请求一个字都没写：上一个 PUT 给朋友的开放还在，没被这次动过。
    let role = h.roles.get("friend").unwrap();
    assert!(
        role.permissions.open_apps.allows_plugin("app.whoami"),
        "friend 不该被这次请求改掉"
    );
}

/// 非主人的设备调 audience 接口：403 permission_required{Owner}。
#[tokio::test]
async fn the_audience_interface_is_owner_only() {
    let h = Harness::start(None).await;
    let device = invite_member(&h, "mia").await;
    install_as_owner(&h, "app.whoami").await;

    let get = send_as(
        &h.app,
        Some(device),
        Method::GET,
        CORE,
        "/_wonton/api/plugins/app.whoami/audience",
        &[],
        "",
    )
    .await;
    assert_eq!(get.status, StatusCode::FORBIDDEN, "{}", get.text());
    assert_eq!(get.error_kind(), Some("permission_required"));
    assert_eq!(get.json()["missing"], "owner");
}
