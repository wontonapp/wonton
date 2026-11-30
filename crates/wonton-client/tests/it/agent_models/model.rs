//! 选用和测试模型：贵的先问一句再存、存好自动测一次，测试结果照插件说的报。

use axum::http::Method;
use serde_json::{Value, json};
use wonton_client::{AgentModelsAction, ModelListState, ModelTestResult, ModelTestState};
use wonton_protocol::{agent_model_current_path, agent_model_list_path, agent_model_test_path};

use super::common::*;

/// 插件提示贵的模型先不存，确认后带上 `confirmed` 再存；存好就自动测一次。
#[tokio::test]
async fn an_expensive_model_waits_for_confirmation() {
    let rig = opened(true).await;
    rig.core.answer(
        Method::GET,
        &agent_model_list_path(PLUGIN, BOT, "openrouter"),
        models(),
    );
    act(
        &rig,
        AgentModelsAction::OpenModelProvider {
            provider: "openrouter".into(),
        },
    );
    wait(&rig, |view| {
        view.provider
            .as_ref()
            .is_some_and(|page| matches!(page.models, ModelListState::Ready { .. }))
    })
    .await;

    let current = agent_model_current_path(PLUGIN, BOT);
    rig.core.answer(
        Method::PUT,
        &current,
        ok(json!({"current": null, "confirm": "这个模型每百万字 15 美元"})),
    );
    act(
        &rig,
        AgentModelsAction::SelectModel {
            model: "openai/gpt".into(),
        },
    );
    let view = wait(&rig, |view| {
        view.provider
            .as_ref()
            .is_some_and(|page| page.confirm.is_some())
    })
    .await;
    assert_eq!(view.provider.unwrap().confirm.unwrap().model, "openai/gpt");
    assert!(view.current.is_none());

    rig.core.answer(
        Method::PUT,
        &current,
        ok(json!({"current": {"provider": "openrouter", "model": "openai/gpt"}})),
    );
    rig.core.answer(
        Method::POST,
        &agent_model_test_path(PLUGIN, BOT),
        ok(json!({"result": "ok", "latency_ms": 300})),
    );
    act(&rig, AgentModelsAction::ConfirmModelSelection);
    let view = wait(&rig, |view| {
        matches!(view.test, Some(ModelTestState::Done { .. }))
    })
    .await;
    assert_eq!(view.current.unwrap().model, "openai/gpt");
    let Some(ModelTestState::Done { result }) = view.test else {
        unreachable!()
    };
    assert_eq!(result.result, ModelTestResult::Ok);
    let bodies: Vec<Value> = rig
        .core
        .seen(&Method::PUT, &current)
        .iter()
        .map(|seen| serde_json::from_str(&seen.body).unwrap())
        .collect();
    assert_eq!(bodies[0].get("confirmed"), None);
    assert_eq!(bodies[1]["confirmed"], true);
}

#[tokio::test]
async fn a_test_reports_what_the_provider_said() {
    let rig = opened(true).await;
    rig.core.answer(
        Method::POST,
        &agent_model_test_path(PLUGIN, BOT),
        ok(json!({"result": "rejected", "message": "key 失效了"})),
    );
    act(&rig, AgentModelsAction::TestModel);
    assert_eq!(rig.app.agent_models().test, Some(ModelTestState::Running));
    let view = wait(&rig, |view| {
        matches!(view.test, Some(ModelTestState::Done { .. }))
    })
    .await;
    let Some(ModelTestState::Done { result }) = view.test else {
        unreachable!()
    };
    assert_eq!(result.result, ModelTestResult::Rejected);
}
