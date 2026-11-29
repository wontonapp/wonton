//! 确认卡片（ADR-0016）：核心记着卡片，经“等你确认”列表（`GET /_wonton/api/confirmations`）和推送交给 App；
//! 这里合成每张卡片现在该怎么显示，把主人的回答和“停止放行时段”发回去。
//!
//! 卡片的正文以核心的列表和单张接口为准，时间线里不再有卡片。这台设备还知道两件核心可能没来得及告诉它的事：
//! 期限到了，以及自己回答的结果、自己停过的放行时段。核心重启后等着的确认没了，卡片不会再有更新，所以期限由
//! 这里来算。手机的时钟快过 10 分钟时，还能回答的卡片会显示成过期；这时宁可让这次操作不执行，Bot 会收到
//! “主人没有确认”，可以再发起一次。

mod answer;
mod answers;
mod errors;
mod push;
mod requests;
mod stop;
mod view;

use std::time::Duration;

use wonton_protocol::{ChatAction, CoreError};

use super::ChatLink;

pub(crate) use answers::Answers;
pub(super) use answers::{AnswerProgress, StopProgress};
pub(crate) use requests::{fetch_card, fetch_list};
pub(super) use view::next_wakeup_of_card;
pub(crate) use view::{card_view, now_ms};

/// 回答的整个请求最多等这么久。核心收到回答马上返回，不等执行。
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

impl ChatLink {
    /// 确认卡片的操作：回答、停掉放行时段、重试取列表。`dispatch` 里确认的动作才路由到这里。
    pub(super) fn confirmation_action(&self, action: ChatAction) -> Result<(), CoreError> {
        match action {
            ChatAction::AnswerConfirmation {
                id,
                answer,
                choice_id,
                secrets,
                settings,
                devices,
            } => self.answer_confirmation(id, answer, choice_id, secrets, settings, devices),
            ChatAction::StopConfirmationWindow { id } => self.stop_confirmation_window(id),
            ChatAction::RetryConfirmations => {
                self.retry_confirmations.notify_one();
                Ok(())
            }
            _ => unreachable!("dispatch only routes confirmation actions here"),
        }
    }
}
