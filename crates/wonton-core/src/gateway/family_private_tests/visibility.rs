//! 成员列表里的 Bot 引用只有管理员看得见，普通成员看不到。

use hyper::{Method, StatusCode};
use serde_json::json;

use super::common::*;
use crate::gateway::family_tests::send_as;
use crate::gateway::router;
use crate::gateway::tests::CORE;

#[tokio::test]
async fn member_administrators_see_bot_references_but_ordinary_members_do_not() {
    let bed = Bed::start().await;
    let (id, alice) = bed.pending("alice", true);
    let reply = bed.approve(&id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    let (id, admin) = bed.pending("admin", false);
    bed.gateway.members.set_role("admin", "admin").unwrap();
    let reply = bed.approve(&id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    let app = router(bed.gateway.clone());
    let reply = send_as(
        &app,
        Some(admin),
        Method::GET,
        CORE,
        wonton_protocol::MEMBERS_PATH,
        &[],
        "",
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    let list = reply.json();
    let alice_record = list["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|member| member["username"] == "alice")
        .unwrap();
    assert_eq!(alice_record["private_bot"], json!(bed.bot("alice")));
    let reply = send_as(
        &app,
        Some(alice),
        Method::GET,
        CORE,
        wonton_protocol::MEMBERS_PATH,
        &[],
        "",
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.text());
    assert_eq!(reply.json()["missing"], "manage_members");
}
