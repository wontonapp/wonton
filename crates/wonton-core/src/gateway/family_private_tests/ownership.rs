//! 家目录改属主被拒时报“权限缺失”，而不是笼统的存储错误。

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;

use crate::members::MemberRecord;
use hyper::{Method, StatusCode};
use iroh::SecretKey;

use super::common::*;
use crate::gateway::family_tests::{bearer, send_as};
use crate::gateway::router;
use crate::gateway::tests::CORE;
use crate::members::Members;

/// 改属主被拒（EPERM/EACCES）不是笼统的存储错误：对外是“权限缺失”，详情写清目录和要求的属主。
/// 目标属主取当前进程的下一个 uid：非 root（CI runner、开发机都是）改属主被拒，正好走 EPERM；
/// root 下 chown 会成功，那批断言不适用，按 hostdir 属主测试的同一处理改为断言批准完成。
#[tokio::test]
async fn a_home_whose_ownership_cannot_be_fixed_is_reported_as_missing_permission() {
    let bed = Bed::start().await;
    let ids = fs::metadata(bed.dir.path()).unwrap();
    let foreign = crate::plugin::hostdir::Owner {
        uid: ids.uid() + 1,
        gid: ids.gid(),
    };
    let members = Arc::new(Members::open(bed.dir.path().join("members.json")).unwrap());
    let gateway = Bed::gateway(
        bed.dir.path(),
        bed.engine.clone(),
        bed.matrix.clone(),
        bed.gateway.tunnel.clone(),
        members,
        foreign,
        false,
        None,
        None,
    );
    let id = {
        gateway
            .members
            .invite(MemberRecord {
                invited_by: None,
                role_id: "family".into(),
                wants_private_bot: false,
                ..MemberRecord::for_test("alice")
            })
            .unwrap();
        let code = gateway.members.issue_pairing_code("alice").unwrap();
        let device = SecretKey::generate().public();
        gateway
            .members
            .request_join(
                code.secret.expose(),
                device,
                "Phone",
                &gateway.tunnel.devices,
            )
            .unwrap();
        gateway
            .members
            .join_requests()
            .iter()
            .find(|request| request.username == "alice")
            .unwrap()
            .id
            .clone()
    };
    let reply = send_as(
        &router(gateway.clone()),
        None,
        Method::POST,
        CORE,
        &wonton_protocol::join_request_approve_path(&id),
        &[
            ("authorization", &bearer()),
            ("content-type", "application/json"),
        ],
        "",
    )
    .await;
    if reply.status == StatusCode::NO_CONTENT {
        // root 下改属主会成功：家目录按配置交给属主，批准照常完成。
        assert!(bed.home("alice").is_dir());
    } else {
        assert_eq!(
            reply.status,
            StatusCode::SERVICE_UNAVAILABLE,
            "{}",
            reply.text()
        );
        assert_eq!(
            reply.error_kind(),
            Some("permission_denied"),
            "{}",
            reply.text()
        );
        assert!(reply.text().contains("core/home/alice"), "{}", reply.text());
        assert!(
            reply
                .text()
                .contains(&format!("{}:{}", foreign.uid, foreign.gid)),
            "{}",
            reply.text()
        );
    }
}
