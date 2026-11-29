//! 列表只给客户端插件。

use super::*;

#[tokio::test]
async fn list_shows_only_clients_plugins() {
    let h = Harness::start(None).await;
    let manifest = PluginPackage::manifest_of(CLIENT_APP, &Languages::default()).unwrap();
    h.manager
        .register_for_test(manifest.clone(), PluginStatus::Running, None);
    h.manager
        .clients_entry_for_test(&manifest.id, "client", false, false);
    let bearer = format!("Bearer {TOKEN}");
    let reply = send_as(
        &h.app,
        None,
        Method::GET,
        CORE,
        &wonton_protocol::clients_path(),
        &[("authorization", &bearer), ("x-wonton-clients", "1")],
        "",
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    let body = reply.json();
    let plugins = body.as_array().unwrap();
    assert_eq!(plugins.len(), 1, "{body}");
    assert_eq!(plugins[0]["id"], "io.wonton.test.client");
    assert!(reply.headers.get("access-control-allow-origin").is_none());
}
