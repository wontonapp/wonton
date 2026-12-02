use serde::{Deserialize, Serialize};

use super::limits::{MAX_MODEL_PROVIDERS, MAX_MODELS_ID_CHARS, MAX_MODELS_TEXT_CHARS};
use super::validation::{ModelsOutputProblem, is_browser_url, optional_text, text};

/// `catalog` 的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelCatalog {
    /// 插件给的顺序。
    pub providers: Vec<ModelProvider>,
    /// 主模型；没选时为空。选了不代表能用，能不能用看 [`ModelTest`](super::test::ModelTest)。
    #[serde(default)]
    pub current: Option<ModelChoice>,
}

/// 一家服务商。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelProvider {
    pub id: String,
    pub name: String,
    /// 插件建议放在前面的；其余进“更多”。
    #[serde(default)]
    pub recommended: bool,
    /// 能怎么接，插件给的顺序。一种都不认识时壳不列这家。
    pub auth: Vec<ModelAuth>,
    /// 填了 key 或登录了。不代表 key 有效。
    #[serde(default)]
    pub connected: bool,
    /// 登录的账号名，或 key 的尾号预览；不会是完整的 key。
    #[serde(default)]
    pub account: Option<String>,
}

/// 一种接法。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ModelAuth {
    /// 填 key。
    ApiKey {
        /// 去哪拿 key，只收 `https://`。
        #[serde(default)]
        key_url: Option<String>,
        /// key 的固定开头，如 `sk-or-`：Android 回到前台时看剪贴板是不是刚复制的 key。
        #[serde(default)]
        key_prefix: Option<String>,
        /// 要不要填服务地址（自定义的 OpenAI 兼容服务商）；不要时为空。
        #[serde(default)]
        base_url: Option<BaseUrlField>,
    },
    /// 设备码登录：App 打开 [`ModelLogin::url`](super::login::ModelLogin::url)、显示码，轮询到批准为止。
    DeviceLogin,
    /// 浏览器授权后回跳 [`MODEL_LOGIN_REDIRECT_URI`](super::limits::MODEL_LOGIN_REDIRECT_URI)。
    BrowserLogin,
    #[serde(other)]
    Other,
}

/// 服务地址的输入框。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BaseUrlField {
    pub required: bool,
    #[serde(default)]
    pub default: Option<String>,
}

/// 选中的模型。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelChoice {
    pub provider: String,
    pub model: String,
}

impl ModelCatalog {
    /// 核心转给 App 之前查一遍：数量、长度、网址。不合格的整份不要，不挑着删。
    pub fn check(&self) -> Result<(), ModelsOutputProblem> {
        if self.providers.len() > MAX_MODEL_PROVIDERS {
            return Err(ModelsOutputProblem("too many providers".into()));
        }
        let mut seen = std::collections::BTreeSet::new();
        for provider in &self.providers {
            text("providers.id", &provider.id, MAX_MODELS_ID_CHARS)?;
            text("providers.name", &provider.name, MAX_MODELS_TEXT_CHARS)?;
            optional_text("providers.account", provider.account.as_deref())?;
            if !seen.insert(provider.id.as_str()) {
                return Err(ModelsOutputProblem(format!(
                    "duplicate provider {}",
                    provider.id
                )));
            }
            for auth in &provider.auth {
                if let ModelAuth::ApiKey {
                    key_url,
                    key_prefix,
                    ..
                } = auth
                {
                    if key_url.as_deref().is_some_and(|url| !is_browser_url(url)) {
                        return Err(ModelsOutputProblem("key_url is not an https URL".into()));
                    }
                    optional_text("key_prefix", key_prefix.as_deref())?;
                }
            }
        }
        if let Some(current) = &self.current {
            current.check()?;
        }
        Ok(())
    }
}

impl ModelChoice {
    pub fn check(&self) -> Result<(), ModelsOutputProblem> {
        text("provider", &self.provider, MAX_MODELS_ID_CHARS)?;
        text("model", &self.model, MAX_MODELS_TEXT_CHARS)
    }
}
