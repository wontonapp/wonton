//! 打开各入口的条件与阻挡。

use super::*;

#[tokio::test]
async fn opening_without_container_is_not_reported_as_success() {
    let h = Harness::start(None).await;
    let manifest = PluginPackage::manifest_of(CLIENT_APP, &Languages::default()).unwrap();
    h.manager
        .register_for_test(manifest.clone(), PluginStatus::Running, None);
    h.manager
        .clients_entry_for_test(&manifest.id, "client", false, false);
    let bearer = format!("Bearer {TOKEN}");
    let path = format!(
        "{}/io.wonton.test.client/entries/public",
        wonton_protocol::clients_path()
    );
    let reply = send_as(
        &h.app,
        None,
        Method::PUT,
        CORE,
        &path,
        &[
            ("authorization", &bearer),
            ("x-wonton-clients", "1"),
            ("content-type", "application/json"),
        ],
        "{\"enabled\":true}",
    )
    .await;
    assert_eq!(reply.json()["error"]["kind"], "core_not_in_container");
    assert!(
        !h.manager
            .record_for_test(&manifest.id)
            .unwrap()
            .clients_entries
            .public
    );
}

#[tokio::test]
async fn open_lan_writes_lan_crt_list_and_reloads() {
    let rig = Rig::start(true, true, true).await;
    let reply = rig.switch("lan", true).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    assert_eq!(
        reply.json()["lan_url"],
        "https://client.lan.home.example.test:8483"
    );
    assert!(rig.crt_list("lan").contains("client.lan.home.example.test"));
    assert_eq!(rig.reloads(), 1);
    assert!(
        rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .lan
    );
    crate::clients::apply::reconcile(&rig.gateway)
        .await
        .unwrap();
    assert!(rig.crt_list("lan").contains("client.lan.home.example.test"));
    assert_eq!(rig.reloads(), 1, "无变化的对账不应重复重载");
    assert_eq!(rig.switch("lan", false).await.status, StatusCode::OK);
    assert!(!rig.crt_list("lan").contains("client.lan.home.example.test"));
}

#[tokio::test]
async fn open_public_without_ingress_conflict() {
    let rig = Rig::start(true, false, true).await;
    let reply = rig.switch("public", true).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.error_kind(), Some("conflict"));
    assert!(
        !rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .public
    );
    assert_eq!(rig.reloads(), 0);
}

#[tokio::test]
async fn setup_pending_blocks_switch() {
    let rig = Rig::start(true, true, true).await;
    rig.h.docker.on_exec(|_, _, _| (1, String::new()));
    let reply = rig.switch("lan", true).await;
    assert_eq!(reply.status, StatusCode::CONFLICT);
    assert_eq!(reply.error_kind(), Some("setup_pending"));
    assert!(
        !rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .lan
    );
    assert_eq!(rig.reloads(), 0);
}

#[tokio::test]
async fn public_switch_kept_while_public_access_off() {
    let rig = Rig::start(true, true, false).await;
    let reply = rig.switch("public", true).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    assert_eq!(reply.json()["blocked"], "public_access_off");
    assert!(reply.json()["public_url"].is_null());
    assert!(
        rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .public
    );
    assert!(!rig.crt_list("public").contains("client.home.example.test"));
}

#[tokio::test]
async fn unavailable_lan_is_not_reported_as_open() {
    let rig = Rig::start(false, true, true).await;
    let reply = rig.switch("lan", true).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.error_kind(), Some("lan_unavailable"));
    assert!(
        !rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .lan
    );
}
