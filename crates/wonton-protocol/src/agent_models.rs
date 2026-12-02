//! Agent 插件的模型接入（ADR-0129）：App 原生地列服务商、填 key、登录、选模型和测试。
//!
//! 两段接口用同一套数据：
//!
//! - **核心 ↔ 插件**：清单 `agent.models` 声明的命令（[`crate::manifest::AgentModels`]），核心经 Docker exec 在这个
//!   Bot 所在的容器里执行，标准输入一行 [`ModelsCommandInput`]，标准输出一行对应操作的结果。退出码见 [`EXIT_INVALID_INPUT`]
//!   等常量；服务商拒了 key、登录被拒、测试不通都不是命令失败，退出码是 0，结果在字段里。
//! - **App ↔ 核心**：按 Bot 的路由（[`agent_models_path`] 等），请求体和响应就是下面这些类型；出错时是核心统一的
//!   `{"error": {"kind", "message", "field"?}}`，`kind` 取 [`AgentModelsFailure`] 的值。
//!
//! 服务商名单、顺序、取 key 的网址全由插件给，核心和 App 不带服务商名单。核心可能比 App 新：多给的字段被忽略，
//! 不认识的枚举值落到 `Other`。

mod catalog;
mod command;
mod failure;
mod key;
mod limits;
mod login;
mod model_list;
mod paths;
mod selection;
mod test;
mod validation;

pub use catalog::{BaseUrlField, ModelAuth, ModelCatalog, ModelChoice, ModelProvider};
pub use command::{ModelsCommandInput, ModelsInvalidInput, ModelsOp};
pub use failure::AgentModelsFailure;
pub use key::{KeyCheck, KeyCheckResult, SaveModelKey};
pub use limits::{
    EXIT_INVALID_INPUT, EXIT_NOT_READY, EXIT_UNKNOWN_TARGET, MAX_LOGIN_POLL_SECS,
    MAX_MODEL_PROVIDERS, MAX_MODELS_ID_CHARS, MAX_MODELS_OUTPUT_BYTES, MAX_MODELS_TEXT_CHARS,
    MAX_PROVIDER_MODELS, MIN_LOGIN_POLL_SECS, MODEL_LOGIN_REDIRECT_URI, MODELS_TEST_TIMEOUT_SECS,
    MODELS_TIMEOUT_SECS,
};
pub use login::{FinishModelLogin, LoginState, ModelLogin, ModelLoginState, StartModelLogin};
pub use model_list::{ModelList, ModelOption};
pub use paths::{
    agent_model_current_path, agent_model_list_path, agent_model_login_finish_path,
    agent_model_login_path, agent_model_login_start_path, agent_model_provider_path,
    agent_model_test_path, agent_models_path,
};
pub use selection::{ModelSelection, SelectModel};
pub use test::{ModelTest, ModelTestResult};
pub use validation::{ModelsOutputProblem, is_browser_url};

#[cfg(test)]
#[path = "agent_models_tests.rs"]
mod tests;
