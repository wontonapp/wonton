//! 卡片在私聊消息里的字段名、核心账号名，以及确认的接口路径。

/// 卡片作为核心账号的消息发在 Wonton 私聊时，消息内容里放卡片的字段。ADR-0016 改成会话内显示后，核心不再这样发，
/// 客户端核心跟着改完连同这个常量一起删。
pub const CARD_FIELD: &str = "app.wonton.confirmation";

/// 核心账号的用户名（`@wonton-core:<server_name>`）。
pub const CORE_LOCALPART: &str = "wonton-core";

/// 回答确认的接口路径。
pub fn answer_path(id: &str) -> String {
    format!("/_wonton/confirmations/{id}")
}

/// 停止放行时段的接口路径（`DELETE`，ADR-0024）。
pub fn window_path(id: &str) -> String {
    format!("/_wonton/confirmations/{id}/window")
}
