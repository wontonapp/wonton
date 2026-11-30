//! `AskAdmin` 的邀请挂住等管理员：批准就交给 Tuwunel 发出去，拒绝就把拒绝还给发起人。

use axum::body::Body;
use hyper::{Method, StatusCode, header};
use serde_json::Value;
use tower::ServiceExt;

use super::common::*;
use super::denying::create_room;

#[tokio::test]
async fn an_ask_admin_invite_waits_for_an_administrator_and_goes_out_on_approval() {
    let rig = start().await;
    let device = rig.member_device("kid");
    let child = rig.roles.get("child").unwrap();
    rig.members.set_role("kid", &child.id).unwrap();
    let baseline = rig.fake.state().rooms.len();

    let app = rig.app.clone();
    let waiting = tokio::spawn(async move {
        let mut request = hyper::Request::builder()
            .method(Method::POST)
            .uri("/_matrix/client/v3/createRoom")
            .header(header::HOST, MATRIX_HOST)
            .header(header::AUTHORIZATION, format!("Bearer {KID_TOKEN}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(create_room(&[REMOTE]).to_string()))
            .unwrap();
        request.extensions_mut().insert(super::TunnelPeer(device));
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
        )
    });

    // 挂住的期间 Tuwunel 上没有新房间：邀请还没发出去。假服务器自带一个管理房间，按基线算。
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(rig.fake.state().rooms.len(), baseline);

    let id = rig.wait_card().await;
    rig.answer(&id, "approve").await;
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
        .await
        .expect("管理员答完邀请请求要返回")
        .unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    let room = body["room_id"].as_str().unwrap().to_owned();
    assert_eq!(
        rig.fake.state().rooms[&room].invited,
        std::collections::BTreeSet::from([REMOTE.to_owned()])
    );
}

#[tokio::test]
async fn a_rejected_friend_invite_refuses_the_inviter() {
    let rig = start().await;
    let device = rig.member_device("kid");
    let child = rig.roles.get("child").unwrap();
    rig.members.set_role("kid", &child.id).unwrap();
    let baseline = rig.fake.state().rooms.len();

    let app = rig.app.clone();
    let waiting = tokio::spawn(async move {
        let mut request = hyper::Request::builder()
            .method(Method::POST)
            .uri("/_matrix/client/v3/createRoom")
            .header(header::HOST, MATRIX_HOST)
            .header(header::AUTHORIZATION, format!("Bearer {KID_TOKEN}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(create_room(&[REMOTE]).to_string()))
            .unwrap();
        request.extensions_mut().insert(super::TunnelPeer(device));
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
        )
    });

    let id = rig.wait_card().await;
    rig.answer(&id, "reject").await;
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
        .await
        .expect("管理员答完邀请请求要返回")
        .unwrap();
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["errcode"], "M_FORBIDDEN");
    assert_eq!(rig.fake.state().rooms.len(), baseline);
}
