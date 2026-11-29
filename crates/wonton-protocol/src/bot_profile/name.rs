use serde::{Deserialize, Serialize};

use super::limits::MAX_BOT_NAME_CHARS;

/// 名字不行的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum BotNameProblem {
    Empty,
    /// 超过 [`MAX_BOT_NAME_CHARS`]。
    TooLong,
    /// 有换行或控制字符。
    ControlCharacters,
    /// 和核心账号或主人的名字一样（不分大小写）：Bot 不能冒充它们。只有家里的服务器查得出来。
    Reserved,
    #[serde(other)]
    Other,
}

/// 名字本身的规则：家里的服务器保存时查，App 在提交之前也用它查。`name` 已经去掉首尾空白。和核心账号、主人重名
/// （[`BotNameProblem::Reserved`]）由家里的服务器另查，它知道这两个名字。
pub fn check_bot_name(name: &str) -> Result<(), BotNameProblem> {
    if name.is_empty() {
        return Err(BotNameProblem::Empty);
    }
    if name.chars().count() > MAX_BOT_NAME_CHARS {
        return Err(BotNameProblem::TooLong);
    }
    if name.chars().any(char::is_control) {
        return Err(BotNameProblem::ControlCharacters);
    }
    Ok(())
}
