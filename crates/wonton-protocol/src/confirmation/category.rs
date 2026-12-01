//! 卡片的类别（工具的风险和原始参数由壳按类别显示）和待确认的工具调用。

use serde::{Deserialize, Serialize};

/// 卡片类别：工具的风险和原始参数由壳按类别显示，其他卡片保留服务器提供的文字和按钮。
/// 未知类别落到 [`ConfirmationCategory::Other`]。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConfirmationCategory {
    /// 这条链用到上限了（ADR-0061 第 10 节），发给链代表的人和链上各 Bot 的归属人：按钮“再给一份”各加一份
    /// 默认上限，全部同意才放开；“先停着”停下整条链。
    ChainLimitReached {
        chain: String,
        kind: crate::ChainLimitKind,
    },
    /// 这个 Bot 要给收件人发这条消息，等归属人同意（ADR-0061 第 9 节）；主人可以对某个收件人放宽（ADR-0024）。
    SendMessage {
        /// 收件人的用户名。
        recipient: String,
        /// 要发的全文。
        body: String,
    },
    /// 工具标题和说明由提供方给出；固定提示由壳本地化，参数默认收起。
    ToolCall { tool: ConfirmationTool },
    /// 比壳新的核心给的未知类别。
    #[serde(other)]
    Other,
}

/// 一次待确认的工具调用，不从参数名或工具名猜测动作和对象。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ConfirmationTool {
    pub name: String,
    pub plugin_title: String,
    /// 未截断的 JSON 参数，只在默认收起的详情里显示。
    pub arguments: String,
    pub impact: ConfirmationToolImpact,
    pub runs_as_root: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConfirmationToolImpact {
    ReadOnly,
    ChangesData,
    Destructive {
        /// 核心能核实的对象名字或摘要；拿不到时为 None，不能把调用方传的 ID 当成名字。
        target: Option<String>,
    },
    #[serde(other)]
    Other,
}
