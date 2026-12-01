//! 开关引起的重建：失败回滚开关、入口和 env；值变了只重建引用它的服务，总开关不改值也不重建。

use super::*;

#[tokio::test]
async fn failed_rebuild_rolls_back_switch_entry_and_env() {
    let home = Home::start().await;
    let id = single();
    let instance = crate::plugin::names::Instance::default();
    let app = instance.container(&id.slug(), "app");
    // 记录全关：按全关登记；先成功开关一轮，让 app 容器带上一份按“全关”渲染的 env。
    home.register(SINGLE_APP, "single", false, false);
    assert_eq!(
        home.switch(SINGLE_ID, "public", true).await.status,
        StatusCode::OK
    );
    assert_eq!(
        home.switch(SINGLE_ID, "public", false).await.status,
        StatusCode::OK
    );
    let before_env = home.docker.env(&app);
    home.docker.fail_next_create(&app, "boom");
    let reply = home.switch(SINGLE_ID, "public", true).await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.text()
    );
    assert_eq!(reply.error_kind(), Some("plugin_unavailable"));
    let record = home.manager.record_for_test(&id).unwrap();
    assert!(!record.clients_entries.public && !record.clients_entries.lan);
    let denied = home.get(&home.host("single"), "/", &entry_public()).await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(home.docker.env(&app), before_env);
}

#[tokio::test]
async fn value_change_rebuilds_only_referencing_services() {
    let home = Home::start().await;
    register(&home);
    let id = single();
    let instance = crate::plugin::names::Instance::default();
    let app = instance.container(&id.slug(), "app");
    let side = instance.container(&id.slug(), "side");
    // 记录先全关，由开关接口打开。
    home.manager
        .clients_entry_for_test(&id, "single", false, false);

    let reply = home.switch(SINGLE_ID, "public", true).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    assert_eq!(reply.json()["effect"], "restart");
    assert_eq!(home.docker.creations(&app), 1);
    assert_eq!(home.docker.creations(&side), 0);
    let env = home.docker.env(&app);
    assert!(
        env.iter()
            .any(|item| item == &format!("WONTON_EXTERNAL_URL=https://{CANONICAL}")),
        "{env:?}"
    );

    let reply = home.switch(SINGLE_ID, "public", false).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    assert_eq!(home.docker.creations(&app), 2);
    assert_eq!(home.docker.creations(&side), 0);

    let reply = home.switch(SINGLE_ID, "public", true).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    assert_eq!(home.docker.creations(&app), 3);
    assert_eq!(home.docker.creations(&side), 0);
}

#[tokio::test]
async fn public_access_switch_does_not_rebuild() {
    let home = Home::start().await;
    register(&home);
    let id = single();
    let instance = crate::plugin::names::Instance::default();
    let app = instance.container(&id.slug(), "app");
    home.manager
        .clients_entry_for_test(&id, "single", false, false);
    assert_eq!(
        home.switch(SINGLE_ID, "public", true).await.status,
        StatusCode::OK
    );
    let value = single_value(&home).await;
    let creations = home.docker.creations(&app);
    home.gateway
        .public_access
        .store(false, std::sync::atomic::Ordering::Relaxed);
    crate::clients::apply::reconcile(&home.gateway)
        .await
        .unwrap();
    assert_eq!(single_value(&home).await, value);
    assert_eq!(
        home.docker.creations(&app),
        creations,
        "总开关不改值也不重建"
    );
}
