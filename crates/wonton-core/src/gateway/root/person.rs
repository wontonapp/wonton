use wonton_protocol::Role;

use super::super::Person;

/// 网关转给插件网页时的“打开者”，值是 Matrix 用户 ID（ADR-0045 第 6 节）。插件网页拿它当说话人：
/// 上游自己的会话认不出走进来的是谁。只由网关写，客户端带的一律剥掉；插件把端口曝到宿主上时
/// 绕过网关的直连可以伪造。方向与 `X-Wonton-On-Behalf-Of` 相反（那个是插件发给核心）。
pub(crate) const WEB_USER_HEADER: &str = "X-Wonton-Web-User";

impl Person {
    pub fn owner(username: &str) -> Self {
        Self {
            username: username.to_owned(),
            role: Role::Owner,
        }
    }

    pub fn member(username: &str) -> Self {
        Self {
            username: username.to_owned(),
            role: Role::Member,
        }
    }

    pub fn is_owner(&self) -> bool {
        self.role == Role::Owner
    }
}
