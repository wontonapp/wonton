//! 夹具：记一个家人并登记他的设备、造一个可安装的 echo 包、以主人身份安装。

use super::*;

/// 记一个家人并把他的设备登记上，角色默认“朋友”（不能装）。
pub(super) async fn invite_member(h: &Harness, username: &str) -> iroh::PublicKey {
    let device = SecretKey::generate().public();
    let mut record = MemberRecord::for_test(username);
    record.role_id = "friend".into();
    h.members.invite(record).unwrap();
    h.tunnel
        .devices
        .add_if(device, None, Some(username.into()), |_| true)
        .unwrap();
    device
}

/// 造一个可安装的 echo 插件包（FakeDocker 建容器、写记录），返回 compose 文本。
pub(super) fn echo_compose() -> String {
    WHOAMI
        .replace("app.whoami", "app.echo")
        .replace("  icon: icon.svg\n", "")
        .replace("  webui:\n    service: web\n    port: 8000\n", "")
}

pub(super) async fn install_as_owner(h: &Harness, id: &str) {
    h.manager
        .install(
            &echo_compose(),
            &[],
            crate::plugin::languages::Languages::default(),
        )
        .await
        .unwrap();
    let _ = id;
}
