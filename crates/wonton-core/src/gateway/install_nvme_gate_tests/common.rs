//! 各行为子模块共用：带磁盘声明的 Echo 包、带 NVMe/SATA 假主机的成员家和管理员卡片小工具。

use super::*;

pub(crate) fn disk_compose(version: &str) -> String {
    echo_compose()
        .replace("spec: '0.4'", "spec: '0.14'")
        .replace("version: 0.1.0", &format!("version: {version}"))
        .replace("services:\n", "services:\n  idle: {image: example/idle}\n")
        .replace(
            "  permissions: []",
            "  permissions: [devices.disk]\n  devices:\n    disk:\n      - {service: web}",
        )
}

pub(crate) async fn disk_gate_fixture() -> (
    crate::plugin::gpu_fake_host::FakeHost,
    Harness,
    iroh::PublicKey,
) {
    let host = crate::plugin::gpu_fake_host::FakeHost::empty();
    host.udev();
    host.disk("sda", "ata-test", "wwn-sata", "SATA", "S1", "8:0");
    host.disk("nvme2n1", "nvme-test", "wwn-nvme", "NVMe", "N1", "259:0");
    host.dev_node("nvme2");
    let h = Harness::start_on_host(host.paths()).await;
    host.mounts(&[(h.data_dir.to_str().unwrap(), "8:0")]);
    let device = invite_member(&h, "mia").await;
    let role = h
        .roles
        .create(&wonton_protocol::RoleDraft {
            name: "要批的".into(),
            permissions: wonton_protocol::Permissions {
                install_apps: wonton_protocol::Gate::AskAdmin,
                ..wonton_protocol::Permissions::strictest()
            },
        })
        .unwrap();
    h.members.set_role("mia", &role.id).unwrap();
    (host, h, device)
}

pub(crate) async fn disk_preview(h: &Harness, version: &str) -> wonton_protocol::InstallPreview {
    let package =
        crate::plugin::PluginPackage::parse(&disk_compose(version), &Languages::default()).unwrap();
    h.manager
        .preview_upload(package, &Languages::default())
        .await
        .unwrap()
}

/// 新旧版本都带一项普通可选权限 `docker.socket`（默认关）的 compose；挂了 socket 的服务
/// 让"声明了就要用到"的校验通过。
pub(crate) fn optional_socket_compose(version: &str) -> String {
    echo_compose()
        .replace("spec: '0.4'", "spec: '0.14'")
        .replace("version: 0.1.0", &format!("version: {version}"))
        .replace(
            "services:\n",
            "services:\n  agent: {image: example/agent, volumes: ['/var/run/docker.sock:/var/run/docker.sock']}\n",
        )
        .replace(
            "  permissions: []",
            "  permissions: []\n  optional_permissions:\n    docker.socket:\n      off_loss: {zh: 看不到容器, en: No containers}",
        )
}

pub(crate) async fn pending_admin_card(h: &Harness) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let reply = send_as(
                &h.app,
                None,
                Method::GET,
                CORE,
                "/_wonton/api/confirmations",
                &[("authorization", bearer().as_str())],
                "",
            )
            .await;
            if let Some(card) = reply.json()["confirmations"]
                .as_array()
                .and_then(|cards| cards.first())
            {
                return card.clone();
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("管理员卡片未出现")
}

pub(crate) async fn answer_admin_card(h: &Harness, card: &Value, answer: &str) {
    let id = card["id"].as_str().unwrap();
    let body = json!({"answer": answer}).to_string();
    let reply = send_as(
        &h.app,
        None,
        Method::POST,
        CORE,
        &format!("/_wonton/confirmations/{id}"),
        &[
            ("authorization", bearer().as_str()),
            ("content-type", "application/json"),
        ],
        &body,
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
}

pub(crate) fn spawn_member_request(
    h: &Harness,
    device: iroh::PublicKey,
    path: &'static str,
    body: Value,
) -> tokio::task::JoinHandle<(StatusCode, String)> {
    let app = h.app.clone();
    tokio::spawn(async move {
        let reply = send_as(
            &app,
            Some(device),
            Method::POST,
            CORE,
            path,
            &[("content-type", "application/json")],
            &body.to_string(),
        )
        .await;
        (reply.status, reply.text().to_owned())
    })
}

pub(crate) fn assert_disk_highest(card: &Value) {
    assert_eq!(card["audience"], "admins");
    assert!(
        card["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|line| { line["permission"] == "devices.disk" && line["risk"] == "highest" })
    );
}

pub(crate) fn spawn_member_yaml(
    h: &Harness,
    device: iroh::PublicKey,
    path: &'static str,
    body: String,
) -> tokio::task::JoinHandle<(StatusCode, String)> {
    let app = h.app.clone();
    tokio::spawn(async move {
        let reply = send_as(
            &app,
            Some(device),
            Method::POST,
            CORE,
            path,
            &[("content-type", "application/yaml")],
            &body,
        )
        .await;
        (reply.status, reply.text().to_owned())
    })
}
