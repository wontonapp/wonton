//! 安装：NVMe 要两张卡（批准和拒绝），SATA 一张卡；yaml 上传被拒不留容器副作用。

use super::*;

#[tokio::test]
async fn ask_admin_nvme_install_requires_two_approvals() {
    for accept in [false, true] {
        let (_host, h, member) = disk_gate_fixture().await;
        let preview = disk_preview(&h, "0.1.0").await;
        let request = json!({
            "source": preview.source, "digest": preview.digest, "plan": preview.plan,
            "grant": ["devices.disk"], "devices": ["disk:nvme:/dev/disk/by-id/nvme-test"],
        });
        let waiting = spawn_member_request(&h, member, "/_wonton/api/plugins", request);
        let first = pending_admin_card(&h).await;
        assert_disk_highest(&first);
        answer_admin_card(&h, &first, "approve").await;
        let second = pending_admin_card(&h).await;
        assert_ne!(first["id"], second["id"]);
        assert_disk_highest(&second);
        let name = crate::plugin::names::container_name("app-echo", "web");
        assert!(h.docker.created(&name).is_none());
        answer_admin_card(&h, &second, if accept { "approve" } else { "reject" }).await;
        let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), waiting)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            status,
            if accept {
                StatusCode::CREATED
            } else {
                StatusCode::FORBIDDEN
            },
            "{body}"
        );
        if accept {
            assert_eq!(
                h.docker.created(&name).unwrap()["HostConfig"]["CapAdd"],
                json!(["SYS_RAWIO", "SYS_ADMIN"])
            );
            let idle = crate::plugin::names::container_name("app-echo", "idle");
            assert!(h.docker.created(&idle).unwrap()["HostConfig"]["CapAdd"].is_null());
        } else {
            assert!(h.docker.created(&name).is_none());
        }
    }
}

#[tokio::test]
async fn ask_admin_sata_install_needs_only_one_approval() {
    let (_host, h, member) = disk_gate_fixture().await;
    let preview = disk_preview(&h, "0.1.0").await;
    let request = json!({
        "source": preview.source, "digest": preview.digest, "plan": preview.plan,
        "grant": ["devices.disk"], "devices": ["disk:/dev/disk/by-id/ata-test"],
    });
    let waiting = spawn_member_request(&h, member, "/_wonton/api/plugins", request);
    let first = pending_admin_card(&h).await;
    answer_admin_card(&h, &first, "approve").await;
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let name = crate::plugin::names::container_name("app-echo", "web");
    assert_eq!(
        h.docker.created(&name).unwrap()["HostConfig"]["CapAdd"],
        json!(["SYS_RAWIO"])
    );
}

#[tokio::test]
async fn ask_admin_upload_nvme_install_rejection_has_no_side_effects() {
    let (_host, h, member) = disk_gate_fixture().await;
    let waiting = spawn_member_yaml(
        &h,
        member,
        "/_wonton/api/plugins?grant=devices.disk&devices=disk%3Anvme%3A%2Fdev%2Fdisk%2Fby-id%2Fnvme-test",
        disk_compose("0.1.0"),
    );
    let first = pending_admin_card(&h).await;
    assert_disk_highest(&first);
    answer_admin_card(&h, &first, "approve").await;
    let second = pending_admin_card(&h).await;
    assert_disk_highest(&second);
    answer_admin_card(&h, &second, "reject").await;
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    let name = crate::plugin::names::container_name("app-echo", "web");
    assert!(h.docker.created(&name).is_none());
}
