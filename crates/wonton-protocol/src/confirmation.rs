//! 敏感操作的确认（ADR-0016）：核心请主人确认的卡片，以及主人的回答。
//!
//! 卡片记在核心里，工具风险由类别和原始值表达，壳负责固定提示。客户端从 `GET /_wonton/api/confirmations`（[`ConfirmationList`]，
//! 见 [`crate::CONFIRMATIONS_PATH`]）取卡片，画在发起的会话里（[`ConfirmationCard::origin`]）和“等你确认”列表里；
//! 新卡片另经推送通知设备。主人点了按钮，客户端经隧道请求 `POST <核心地址>/_wonton/confirmations/{id}`
//! （[`answer_path`]），请求体是 [`ConfirmationAnswer`]，响应是 [`ConfirmationReply`]；回答过的、过期的得到 409。
//! 没有配对设备的地方（开发环境）用主人令牌请求同一个接口。

mod answer;
mod card;
mod category;
mod list;
mod paths;
#[cfg(test)]
mod tests;
mod view;
mod window;

pub use answer::{Answer, ConfirmationAnswer, ConfirmationReply, ConfirmationState};
pub use card::{CardAudience, CardChoice, CardLine, ConfirmationCard, OnBehalfView};
pub use category::{ConfirmationCategory, ConfirmationTool, ConfirmationToolImpact};
pub use list::ConfirmationList;
pub use paths::{CARD_FIELD, CORE_LOCALPART, answer_path, window_path};
pub use view::{ConfirmationView, WindowView};
pub use window::{ConfirmationWindow, WindowEnd};
