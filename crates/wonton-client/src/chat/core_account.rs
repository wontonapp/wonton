//! 核心账号：通知房间认定的发送者，和登录的账号在同一台服务器上。

use wonton_matrix::{OwnedUserId, UserId};
use wonton_protocol::CORE_LOCALPART;

/// 核心账号：和登录的账号 `own_user` 在同一台服务器上。通知房间（核心发插件通知、邮件的私聊）以它认，
/// 别人发的同样结构的内容是普通消息。
pub(crate) fn core_account(own_user: &UserId) -> OwnedUserId {
    format!("@{CORE_LOCALPART}:{}", own_user.server_name())
        .parse()
        .expect("the account's server name with the fixed core localpart is still a valid user ID")
}
