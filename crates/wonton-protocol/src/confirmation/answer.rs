//! 主人的回答、回答的请求体和回答之后的状态。

use serde::{Deserialize, Serialize};

/// 主人的回答。不认识的值怎么处理见 ADR-0016 第 3 步。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Approve,
    /// 同意，范围比 [`Answer::Approve`] 大一层：存文件的卡片上是“允许存进整个共享文件夹”（ADR-0027）。
    ApproveWider,
    /// 同意，并在一段时间内放行这个 Bot 对这个插件的调用（ADR-0024）。时长由核心决定。
    AllowWindow,
    Reject,
    /// 不认识的回答，不能发给核心。
    #[serde(other)]
    Unknown,
}

/// 确认的状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConfirmationState {
    /// 等主人回答。
    Pending,
    /// 主人确认了，正在执行。
    Running,
    /// 执行完了；`message` 是结果，比如装好的插件和它的网页地址。
    Succeeded { message: String },
    /// 执行失败；`message` 是原因。
    Failed { message: String },
    /// 发给插件了，但没等到结果（超时、连接断了）：可能已经执行了。`message` 写明为什么不确定。
    Uncertain { message: String },
    /// 主人拒绝了，没有执行。
    Rejected,
    /// 主人没在期限内回答，没有执行。
    Expired,
}

/// `POST /_wonton/confirmations/{id}` 的请求体。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ConfirmationAnswer {
    pub answer: Answer,
    /// 点的那个按钮的 [`crate::CardChoice::choice_id`]。和卡片上的按钮对不上时返回 400 `invalid_input`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub choice_id: Option<String>,
    /// 装插件、升级插件的卡片要主人填的密钥（ADR-0064），键是卡片列的项；别的卡片带上时返回 400 `invalid_input`。
    #[serde(default)]
    pub secrets: crate::SecretValues,
    /// 装插件、升级插件的卡片要主人填的设置（ADR-0077），键是卡片表单的项；校验不过返回 400 `settings_invalid`。
    #[serde(default)]
    pub settings: crate::SettingValues,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<String>,
}

/// 回答之后卡片的状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ConfirmationReply {
    pub state: ConfirmationState,
}
