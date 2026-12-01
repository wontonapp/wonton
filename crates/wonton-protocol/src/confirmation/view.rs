//! 一张卡片现在该怎么画，以及卡片上的放行时段现在的样子。

use serde::{Deserialize, Serialize};

use crate::ChatProblem;

use super::answer::Answer;
use super::card::ConfirmationCard;

/// 一张确认卡片现在该怎么画：会话里、“等你确认”列表里都用它。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ConfirmationView {
    /// 客户端核心已经算上了自己知道的：期限过了没等到核心的更新，`state` 就是过期；核心收下回答后，`state` 不等卡片
    /// 更新就变。`choices` 只有现在能回答的按钮，不等回答时为空，[`Answer::Unknown`] 的按钮也已去掉，壳直接渲染。
    pub card: ConfirmationCard,
    /// 正在发给核心的回答。这时按钮还在，但不能点。
    pub sending: Option<Answer>,
    /// 正在发的是哪个按钮：[`Self::sending`] 相同的按钮靠它区分。
    pub sending_choice_id: Option<String>,
    /// 最近一次回答没成的原因。连接断了、核心出错时按钮还在，可以再点；核心不收（回答过了、没有这个确认）时按钮
    /// 消失，原因是 `InvalidInput`。
    pub problem: Option<ChatProblem>,
    /// 这张卡片打开的放行时段现在的样子，已经算上这台设备知道的：到期了、自己点了“停止”。
    pub window: Option<WindowView>,
}

/// 卡片上的放行时段（ADR-0024）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum WindowView {
    /// 生效中：显示到期时间和“停止”。
    Active {
        expires_at_ms: u64,
        /// 正在发“停止”。这时按钮还在，但不能点。
        stopping: bool,
        /// 最近一次“停止”没成的原因。时段还在生效，可以再点。
        problem: Option<ChatProblem>,
    },
    Ended {
        note: String,
    },
}
