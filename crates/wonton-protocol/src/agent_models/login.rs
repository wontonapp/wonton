use serde::{Deserialize, Serialize};

use super::limits::{MAX_LOGIN_POLL_SECS, MAX_MODELS_ID_CHARS, MIN_LOGIN_POLL_SECS};
use super::validation::{ModelsOutputProblem, is_browser_url, optional_text, text};

/// `POST` [`agent_model_login_start_path`](super::paths::agent_model_login_start_path) 的请求体。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartModelLogin {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirect_uri: Option<String>,
}

/// `login_start` 的结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelLogin {
    pub session: String,
    /// 在 App 里打开的网址，只收 `https://`。设备码登录时尽量带上码。
    pub url: String,
    /// 设备码；网址里没带码时 App 大字显示、可复制。
    #[serde(default)]
    pub code: Option<String>,
    /// 多少秒后这次登录作废。
    pub expires_in: u32,
    /// 隔几秒轮询一次。
    pub interval: u32,
}

impl ModelLogin {
    /// 网址只收 https；轮询间隔落到 [`MIN_LOGIN_POLL_SECS`]..=[`MAX_LOGIN_POLL_SECS`]。
    pub fn checked(mut self) -> Result<Self, ModelsOutputProblem> {
        text("session", &self.session, MAX_MODELS_ID_CHARS)?;
        if !is_browser_url(&self.url) {
            return Err(ModelsOutputProblem("login url is not an https URL".into()));
        }
        optional_text("code", self.code.as_deref())?;
        self.interval = self
            .interval
            .clamp(MIN_LOGIN_POLL_SECS, MAX_LOGIN_POLL_SECS);
        Ok(self)
    }
}

/// `POST` [`agent_model_login_finish_path`](super::paths::agent_model_login_finish_path) 的请求体：回跳到 App 的完整网址。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishModelLogin {
    pub callback_url: String,
}

/// `login_poll`、`login_finish` 的结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelLoginState {
    pub state: LoginState,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum LoginState {
    Pending,
    /// 登好了，凭据已存进这个 Bot。
    Approved,
    /// 在服务商那边点了拒绝。
    Denied,
    Expired,
    Failed,
    #[serde(other)]
    Other,
}
