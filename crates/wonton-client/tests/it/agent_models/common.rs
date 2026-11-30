//! 各行为子模块共用的夹具：一个 Bot、假核心回的目录和模型，以及打开页面、等状态、发动作。

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use wonton_client::{
    Action, AgentModelsAction, AgentModelsState, AgentModelsViewModel, ModelLoginBrowser,
};
use wonton_protocol::{
    BotRef, MODEL_LOGIN_REDIRECT_URI, agent_model_login_start_path, agent_models_path,
};

use crate::plugins::rig::{Canned, Rig, WAIT};

pub(crate) const PLUGIN: &str = "ai.nous.hermes";
pub(crate) const BOT: &str = "default";
/// 插件拼的会话号带 `:`：路径里要编成一段。
pub(crate) const SESSION: &str = "nous:abc/1";

pub(crate) fn bot() -> BotRef {
    BotRef {
        plugin_id: PLUGIN.into(),
        bot: BOT.into(),
    }
}

pub(crate) fn ok(value: Value) -> Canned {
    Canned(StatusCode::OK.as_u16(), value.to_string())
}

pub(crate) fn provider(
    id: &str,
    name: &str,
    recommended: bool,
    auth: Value,
    connected: bool,
) -> Value {
    json!({
        "id": id, "name": name, "recommended": recommended, "auth": auth,
        "connected": connected, "account": null,
    })
}

pub(crate) fn key_auth() -> Value {
    json!([{"type": "api_key", "key_url": "https://openrouter.example/keys", "key_prefix": "sk-or-"}])
}

pub(crate) fn catalog(connected: bool) -> Value {
    json!({
        "providers": [
            provider("openrouter", "OpenRouter", true, key_auth(), connected),
            provider("nous", "Nous Portal", true, json!([{"type": "device_login"}]), false),
            provider("deepseek", "DeepSeek", false, key_auth(), false),
            provider("xai", "xAI", false, key_auth(), false),
            provider("future", "Future", false, json!([{"type": "quantum_login"}]), false),
        ],
        "current": null,
    })
}

pub(crate) fn models() -> Canned {
    ok(json!({"models": [
        {"id": "openai/gpt", "name": "GPT", "recommended": false},
        {"id": "anthropic/claude-sonnet", "name": null, "recommended": true},
    ]}))
}

pub(crate) fn act(rig: &Rig, action: AgentModelsAction) {
    rig.app
        .dispatch(Action::AgentModels { action })
        .expect("动作被拒");
}

pub(crate) async fn wait(
    rig: &Rig,
    mut done: impl FnMut(&AgentModelsViewModel) -> bool,
) -> AgentModelsViewModel {
    let updates = rig.app.subscribe_agent_models();
    let waiting = async {
        loop {
            let view = rig.app.agent_models();
            if done(&view) {
                return view;
            }
            updates.next().await.expect("订阅提前结束");
        }
    };
    tokio::time::timeout(WAIT, waiting)
        .await
        .unwrap_or_else(|_| panic!("等待超时，当前：{:?}", rig.app.agent_models()))
}

/// 连上、打开默认 Bot 的模型页，等目录到。
pub(crate) async fn opened(connected: bool) -> Rig {
    let rig = Rig::new().await;
    rig.connected().await;
    rig.core.answer_always(
        Method::GET,
        &agent_models_path(PLUGIN, BOT),
        ok(catalog(connected)),
    );
    act(&rig, AgentModelsAction::OpenAgentModels { bot: bot() });
    wait(&rig, |view| view.state == AgentModelsState::Ready).await;
    rig
}

pub(crate) fn ids(rows: &[wonton_client::ModelProviderRow]) -> Vec<&str> {
    rows.iter().map(|row| row.id.as_str()).collect()
}

/// OpenRouter 只给浏览器授权，开始了一次登录：授权网址带着 `state=s1`。
pub(crate) async fn browser_login_started() -> Rig {
    let rig = Rig::new().await;
    rig.connected().await;
    let mut browser = catalog(false);
    browser["providers"][0]["auth"] = json!([{"type": "browser_login"}]);
    rig.core
        .answer_always(Method::GET, &agent_models_path(PLUGIN, BOT), ok(browser));
    act(&rig, AgentModelsAction::OpenAgentModels { bot: bot() });
    wait(&rig, |view| view.state == AgentModelsState::Ready).await;
    act(
        &rig,
        AgentModelsAction::OpenModelProvider {
            provider: "openrouter".into(),
        },
    );
    let start = agent_model_login_start_path(PLUGIN, BOT, "openrouter");
    rig.core.answer(
        Method::POST,
        &start,
        ok(json!({
            "session": SESSION, "url": "https://openrouter.example/auth?client=w&state=s1",
            "expires_in": 600, "interval": 5,
        })),
    );
    act(&rig, AgentModelsAction::StartModelLogin);
    let view = wait(&rig, |view| {
        view.provider
            .as_ref()
            .is_some_and(|page| page.login.is_some())
    })
    .await;
    assert_eq!(
        view.provider.unwrap().login.unwrap().browser,
        ModelLoginBrowser::Redirect
    );
    let start_body: Value =
        serde_json::from_str(&rig.core.seen(&Method::POST, &start)[0].body).unwrap();
    assert_eq!(start_body["redirect_uri"], MODEL_LOGIN_REDIRECT_URI);
    rig
}
