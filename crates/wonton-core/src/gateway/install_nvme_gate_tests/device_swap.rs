//! 确认卡到执行之间设备换了：SATA 那张卡授权不了替换上去的 NVMe。

use super::*;

#[tokio::test]
async fn ask_admin_sata_confirmation_cannot_authorize_replaced_nvme() {
    let (host, h, member) = disk_gate_fixture().await;
    let preview = disk_preview(&h, "0.1.0").await;
    let request = json!({
        "source": preview.source, "digest": preview.digest, "plan": preview.plan,
        "grant": ["devices.disk"], "devices": ["disk:/dev/disk/by-id/ata-test"],
    });
    let waiting = spawn_member_request(&h, member, "/_wonton/api/plugins", request);
    let first = pending_admin_card(&h).await;
    let before = h.docker.writes();
    let aliases = host.dev().join("disk/by-id");
    for alias in ["ata-test", "nvme-test", "wwn-nvme"] {
        std::fs::remove_file(aliases.join(alias)).unwrap();
    }
    std::os::unix::fs::symlink("../../nvme2n1", aliases.join("ata-test")).unwrap();
    answer_admin_card(&h, &first, "approve").await;
    let (status, body) = tokio::time::timeout(std::time::Duration::from_secs(10), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(h.docker.writes(), before);
    let name = crate::plugin::names::container_name("app-echo", "web");
    assert!(h.docker.created(&name).is_none());
}
