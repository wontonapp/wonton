//! 并发批准只共用一个家庭群；设备自己重试要管理成员的权限。

use hyper::{Method, StatusCode};
use wonton_protocol::FAMILY_ROOM_SYNC_PATH;

use crate::gateway::family_tests::send_as;
use crate::gateway::tests::CORE;

use super::common::*;

#[tokio::test]
async fn concurrent_approvals_share_one_room_and_retry_requires_member_management() {
    let f = Family::start().await;
    let (alice, device) = f.pending("alice", "family");
    let (bob, _) = f.pending("bob", "admin");
    let (a, b) = tokio::join!(f.approve(&alice), f.approve(&bob));
    assert_eq!(a.status, StatusCode::NO_CONTENT, "{}", a.text());
    assert_eq!(b.status, StatusCode::NO_CONTENT, "{}", b.text());
    f.assert_people(&f.room(), &[("alice", 0), ("bob", 100)]);
    let reply = send_as(
        &f.app,
        Some(device),
        Method::POST,
        CORE,
        FAMILY_ROOM_SYNC_PATH,
        &[],
        "",
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.text());
    assert_eq!(reply.json()["missing"], "manage_members");
    let admin = f.gateway.tunnel.devices.of_user("bob")[0].id;
    let reply = send_as(
        &f.app,
        Some(admin),
        Method::POST,
        CORE,
        FAMILY_ROOM_SYNC_PATH,
        &[],
        "",
    )
    .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
}
