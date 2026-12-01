//! 一张确认卡片和它的零件：说明行、按钮、发给谁、替谁办事。

use serde::{Deserialize, Serialize};

use super::answer::{Answer, ConfirmationState};
use super::category::ConfirmationCategory;
use super::window::ConfirmationWindow;

/// 一张确认卡片。提供方文字原样显示，类别对应的固定提示由壳本地化。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ConfirmationCard {
    /// 这次确认的 ID，回答时带上。
    pub id: String,
    pub state: ConfirmationState,
    /// 动作的显示标题；插件工具用提供方标题，没有时用工具原名。
    pub title: String,
    /// 说明行，按顺序显示。
    pub lines: Vec<CardLine>,
    /// 按钮，按顺序显示；只在 [`ConfirmationState::Pending`] 时可点。
    pub choices: Vec<CardChoice>,
    /// 到期时间，Unix 毫秒。
    pub expires_at_ms: u64,
    /// 这张卡片打开的放行时段（ADR-0024）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<ConfirmationWindow>,
    /// 这张卡片要装或要更新的插件（ADR-0033）。批准后插件有网页时，壳显示“打开”和“放到底栏”。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_id: Option<String>,
    /// 装插件、升级插件的卡片要主人填的密钥（ADR-0064）：壳按它渲染原生表单，值随回答的
    /// [`crate::ConfirmationAnswer::secrets`] 带回。别的卡片是空列表。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secret_inputs: Vec<crate::SecretInput>,
    /// 要主人填的设置（ADR-0077）：壳用同一套原生控件画，值随回答的 [`crate::ConfirmationAnswer::settings`] 带回。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<crate::SettingsForm>,
    /// Raw permission categories and risks disclosed before execution.
    #[serde(default)]
    pub permissions: Vec<crate::PermissionLine>,
    /// Host device choices; IDs are submitted explicitly by the owner.
    #[serde(default)]
    pub devices: Vec<crate::PluginDevice>,
    /// 谁请主人确认。核心自己发起的（如服务器配对，ADR-0050）为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub requester: Option<crate::ConfirmationRequester>,
    /// 类别特有的风险、详情或跳转所需的原始值。未分类时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub category: Option<ConfirmationCategory>,
    /// 卡片显示在哪个会话，核心核对过主人和发起的 Bot 都在这个房间。为空时只在“等你确认”列表里。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub origin: Option<crate::ConfirmationOrigin>,
    /// 这张卡片替谁办事（ADR-0088 第 5 节）：私人 Bot 替它的归属人。核心确认不了时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub on_behalf: Option<OnBehalfView>,
    /// 谁能回答（ADR-0088）。
    #[serde(default)]
    pub audience: CardAudience,
    /// 回答了的人的 Matrix 用户 ID：发给所有管理员的卡片，别的管理员看到“已由某某处理”。还没回答时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub answered_by: Option<String>,
}

/// 卡片替谁办事：显示名由核心按成员记录取好，壳只用它写字。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct OnBehalfView {
    pub user_id: String,
    pub display_name: String,
}

/// 一张卡片发给谁。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum CardAudience {
    /// 发给 Bot 的归属人（共享 Bot 是主人），ADR-0045。
    #[default]
    Keeper,
    /// 发给所有管理员（主人和有“管理成员”的人），谁先答算谁的（ADR-0088）。
    Admins,
    #[serde(other)]
    Other,
}

/// 卡片上的一行说明。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CardLine {
    pub text: String,
    /// 醒目显示：高权限、删除数据这类主人必须看清的内容。
    pub emphasis: bool,
}

/// 卡片上的一个按钮。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CardChoice {
    pub answer: Answer,
    pub label: String,
    /// Agent 自己的选项（ADR-0035）：一张卡片上可以有多个同为同意或拒绝的按钮，靠它区分。回答时原样带回。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub choice_id: Option<String>,
}
