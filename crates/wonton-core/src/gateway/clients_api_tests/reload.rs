//! 重载成功之前不发布打开。

use super::*;

#[tokio::test]
async fn opening_is_not_published_until_reload_succeeds() {
    let rig = Rig::start_with_reload(true, true, true, "Success=1\n", true, None).await;
    let hold = rig.gate.as_ref().unwrap().1.clone();
    let release = rig.gate.as_ref().unwrap().0.clone();
    let gateway = rig.gateway.clone();
    let id = rig.id.clone();
    let opening = tokio::spawn(async move {
        crate::clients::apply::set_entry(&gateway, &id, crate::clients::state::Kind::Public, true)
            .await
            .map_err(|error| error.message)
    });
    tokio::time::timeout(std::time::Duration::from_secs(5), hold.notified())
        .await
        .unwrap();
    let state = rig
        .gateway
        .clients
        .resolve("client", crate::clients::state::Kind::Public)
        .unwrap()
        .unwrap();
    assert!(!state.switches.public);
    assert!(
        !rig.h
            .manager
            .record_for_test(&rig.id)
            .unwrap()
            .clients_entries
            .public
    );
    release.notify_one();
    opening.await.unwrap().unwrap();
    assert!(
        rig.gateway
            .clients
            .resolve("client", crate::clients::state::Kind::Public)
            .unwrap()
            .unwrap()
            .switches
            .public
    );
}
