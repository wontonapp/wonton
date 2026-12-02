use serde::{Deserialize, Serialize};

use crate::SecretString;

/// 核心交给插件命令的一行输入。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelsCommandInput {
    #[serde(flatten)]
    pub op: ModelsOp,
    /// 哪个 Bot（插件规范 `bots` 里的 Bot 名）。
    pub bot: String,
    /// App 的语言，从最想要的排起（BCP 47）。核心发的标签都是小写（如 `zh-hans`），插件比较时不要区分大小写。
    /// 插件写给人看的那一句按它挑。
    pub languages: Vec<String>,
}

/// 一次操作和它的参数。`key` 是 [`SecretString`]，打日志不会露出来。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ModelsOp {
    Catalog,
    SaveKey {
        provider: String,
        key: SecretString,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base_url: Option<String>,
    },
    Disconnect {
        provider: String,
    },
    LoginStart {
        provider: String,
        /// 只给 `browser_login`：[`MODEL_LOGIN_REDIRECT_URI`](super::limits::MODEL_LOGIN_REDIRECT_URI)。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        redirect_uri: Option<String>,
    },
    LoginPoll {
        session: String,
    },
    LoginFinish {
        session: String,
        callback_url: String,
    },
    LoginCancel {
        session: String,
    },
    Models {
        provider: String,
    },
    Select {
        provider: String,
        model: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        confirmed: bool,
    },
    Test,
}

/// 命令退出 [`EXIT_INVALID_INPUT`](super::limits::EXIT_INVALID_INPUT) 时的输出，核心原样转成 `invalid_input`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelsInvalidInput {
    /// 哪个字段不对，如 `key`、`base_url`；说不清时为空。
    #[serde(default)]
    pub field: Option<String>,
    pub message: String,
}
