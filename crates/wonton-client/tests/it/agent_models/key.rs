//! 存 key：请求体带 key，认了就显示已接好并取出模型；填错时标到输入框旁。

use axum::http::Method;
use serde_json::{Value, json};
use wonton_client::{
    AgentModelsAction, AgentModelsReason, AgentModelsState, KeyCheckResult, ModelListState,
    SecretString,
};
use wonton_protocol::{agent_model_list_path, agent_model_provider_path, agent_models_path};

use crate::plugins::rig::Canned;

use super::common::*;

/// 存 key：请求体带 key，服务商认了就显示“已接好”并取出模型。
#[tokio::test]
async fn a_saved_key_connects_the_provider_and_lists_its_models() {
    let rig = opened(false).await;
    act(
        &rig,
        AgentModelsAction::OpenModelProvider {
            provider: "openrouter".into(),
        },
    );
    let view = wait(&rig, |view| view.provider.is_some()).await;
    let page = view.provider.unwrap();
    assert_eq!(page.models, ModelListState::NotConnected);
    assert_eq!(page.key.unwrap().key_prefix.as_deref(), Some("sk-or-"));

    let path = agent_model_provider_path(PLUGIN, BOT, "openrouter");
    rig.core
        .answer(Method::PUT, &path, ok(json!({"check": "accepted"})));
    rig.core.answer_always(
        Method::GET,
        &agent_models_path(PLUGIN, BOT),
        ok(catalog(true)),
    );
    rig.core.answer(
        Method::GET,
        &agent_model_list_path(PLUGIN, BOT, "openrouter"),
        models(),
    );
    act(
        &rig,
        AgentModelsAction::SaveModelKey {
            key: SecretString::new("sk-or-secret"),
            base_url: None,
        },
    );
    let view = wait(&rig, |view| {
        view.provider.as_ref().is_some_and(|page| {
            page.row.connected && matches!(page.models, ModelListState::Ready { .. })
        })
    })
    .await;
    let page = view.provider.unwrap();
    assert!(!page.busy);
    assert_eq!(page.key_check.unwrap().check, KeyCheckResult::Accepted);
    let ModelListState::Ready { models } = page.models else {
        unreachable!()
    };
    assert_eq!(models[0].id, "anthropic/claude-sonnet", "推荐的排第一");
    let body: Value = serde_json::from_str(&rig.core.seen(&Method::PUT, &path)[0].body).unwrap();
    assert_eq!(body, json!({"key": "sk-or-secret"}));
}

/// 填错的 key：页面照旧，原因带上是哪一项，壳标到输入框旁。
#[tokio::test]
async fn a_rejected_input_names_the_field_and_keeps_the_page() {
    let rig = opened(false).await;
    act(
        &rig,
        AgentModelsAction::OpenModelProvider {
            provider: "deepseek".into(),
        },
    );
    let body = json!({"error": {"kind": "invalid_input", "message": "不像 key", "field": "key"}});
    rig.core.answer(
        Method::PUT,
        &agent_model_provider_path(PLUGIN, BOT, "deepseek"),
        Canned(400, body.to_string()),
    );
    act(
        &rig,
        AgentModelsAction::SaveModelKey {
            key: SecretString::new("x"),
            base_url: None,
        },
    );
    let view = wait(&rig, |view| view.action_problem.is_some()).await;
    let problem = view.action_problem.unwrap();
    assert_eq!(problem.reason, AgentModelsReason::InvalidInput);
    assert_eq!(problem.field.as_deref(), Some("key"));
    assert_eq!(view.state, AgentModelsState::Ready);
    assert!(!view.provider.unwrap().busy);
}
