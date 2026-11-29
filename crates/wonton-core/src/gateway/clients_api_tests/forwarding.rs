//! 打开后的转发保留原主机头。

use super::*;

#[tokio::test]
async fn switched_entry_forwards_without_rewriting_host() {
    use crate::clients::state::Kind;
    use crate::gateway::tests::Reply;
    let rig = Rig::start(true, true, true).await;
    let request = || {
        hyper::Request::builder()
            .uri("/files?item=one")
            .header("host", "client.home.example.test:18443")
            .header("x-wonton-entry", "public")
            .body(axum::body::Body::empty())
            .unwrap()
    };
    let closed = Reply::of(
        crate::gateway::clients_entry::dispatch(
            &rig.gateway,
            request(),
            "client".into(),
            Kind::Public,
        )
        .await,
    )
    .await;
    assert_eq!(closed.status, StatusCode::FORBIDDEN);
    assert_eq!(rig.switch("public", true).await.status, StatusCode::OK);
    let opened = Reply::of(
        crate::gateway::clients_entry::dispatch(
            &rig.gateway,
            request(),
            "client".into(),
            Kind::Public,
        )
        .await,
    )
    .await;
    assert_eq!(opened.status, StatusCode::OK);
    assert_eq!(
        opened.json()["headers"]["host"],
        "client.home.example.test:18443"
    );
    assert_eq!(
        opened.json()["headers"]["x-forwarded-host"],
        "client.home.example.test:18443"
    );
    assert!(opened.json()["headers"]["x-wonton-entry"].is_null());
    assert_eq!(rig.switch("public", false).await.status, StatusCode::OK);
    let closed = Reply::of(
        crate::gateway::clients_entry::dispatch(
            &rig.gateway,
            request(),
            "client".into(),
            Kind::Public,
        )
        .await,
    )
    .await;
    assert_eq!(closed.status, StatusCode::FORBIDDEN);
}
