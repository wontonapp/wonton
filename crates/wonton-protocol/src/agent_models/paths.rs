use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

/// `GET`：这个 Bot 的 [`ModelCatalog`](super::catalog::ModelCatalog)。插件没声明 `agent.models` 时是 `unsupported`。
pub fn agent_models_path(plugin_id: &str, bot: &str) -> String {
    format!("/_wonton/api/bots/{}/{}/models", seg(plugin_id), seg(bot))
}

/// `PUT` 请求体 [`SaveModelKey`](super::key::SaveModelKey)，返回 [`KeyCheck`](super::key::KeyCheck)；`DELETE` 断开这家（填的 key 或登录都去掉），返回 204。
pub fn agent_model_provider_path(plugin_id: &str, bot: &str, provider: &str) -> String {
    format!(
        "{}/providers/{}",
        agent_models_path(plugin_id, bot),
        seg(provider)
    )
}

/// `GET`：这家的 [`ModelList`](super::model_list::ModelList)。
pub fn agent_model_list_path(plugin_id: &str, bot: &str, provider: &str) -> String {
    format!(
        "{}/models",
        agent_model_provider_path(plugin_id, bot, provider)
    )
}

/// `POST` 请求体 [`StartModelLogin`](super::login::StartModelLogin)，返回 [`ModelLogin`](super::login::ModelLogin)。
pub fn agent_model_login_start_path(plugin_id: &str, bot: &str, provider: &str) -> String {
    format!(
        "{}/login",
        agent_model_provider_path(plugin_id, bot, provider)
    )
}

/// `GET` 轮询，返回 [`ModelLoginState`](super::login::ModelLoginState)；`DELETE` 取消，返回 204。
pub fn agent_model_login_path(plugin_id: &str, bot: &str, session: &str) -> String {
    format!(
        "{}/logins/{}",
        agent_models_path(plugin_id, bot),
        seg(session)
    )
}

/// `POST` 请求体 [`FinishModelLogin`](super::login::FinishModelLogin)，返回 [`ModelLoginState`](super::login::ModelLoginState)。只给 `browser_login`。
pub fn agent_model_login_finish_path(plugin_id: &str, bot: &str, session: &str) -> String {
    format!("{}/finish", agent_model_login_path(plugin_id, bot, session))
}

/// `PUT` 请求体 [`SelectModel`](super::selection::SelectModel)，返回 [`ModelSelection`](super::selection::ModelSelection)。
pub fn agent_model_current_path(plugin_id: &str, bot: &str) -> String {
    format!("{}/current", agent_models_path(plugin_id, bot))
}

/// `POST`，没有请求体，返回 [`ModelTest`](super::test::ModelTest)。会真发一条很短的请求，可能计费。
pub fn agent_model_test_path(plugin_id: &str, bot: &str) -> String {
    format!("{}/test", agent_models_path(plugin_id, bot))
}

/// 路径段里除了 RFC 3986 的非保留字符都编码：插件 ID 的点照原样，服务商 ID 里的 `:`、`/` 编进一段。
const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

fn seg(value: &str) -> String {
    utf8_percent_encode(value, SEGMENT).to_string()
}
