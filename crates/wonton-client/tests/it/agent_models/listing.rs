//! 目录：服务商分成推荐和可搜的其余项，打开失败的类别原样给壳。

use axum::http::Method;
use wonton_client::{AgentModelsAction, AgentModelsReason, AgentModelsState};
use wonton_protocol::agent_models_path;

use crate::plugins::rig::{Canned, Rig, core_error};

use super::common::*;

#[tokio::test]
async fn providers_split_into_recommended_and_a_searchable_rest() {
    let rig = opened(false).await;
    let view = rig.app.agent_models();
    assert_eq!(ids(&view.recommended), ["openrouter", "nous"]);
    // App 不认识的接法那家不列。
    assert_eq!(ids(&view.more), ["deepseek", "xai"]);

    act(
        &rig,
        AgentModelsAction::SearchModelProviders {
            text: "DEEP".into(),
        },
    );
    let view = wait(&rig, |view| view.more.len() == 1).await;
    assert_eq!(ids(&view.more), ["deepseek"]);
    assert_eq!(view.recommended.len(), 2);
}

/// 核心分好的类别原样给壳；本地代理自己回的（没有错误体）按状态码算连不上。
#[tokio::test]
async fn failures_keep_their_reason() {
    let rig = Rig::new().await;
    rig.connected().await;
    let path = agent_models_path(PLUGIN, BOT);
    rig.core.answer(
        Method::GET,
        &path,
        core_error(503, "not_ready", "Bot 还没起来"),
    );
    act(&rig, AgentModelsAction::OpenAgentModels { bot: bot() });
    let view = wait(&rig, |view| {
        matches!(view.state, AgentModelsState::Failed { .. })
    })
    .await;
    let AgentModelsState::Failed { problem } = view.state else {
        unreachable!()
    };
    assert_eq!(problem.reason, AgentModelsReason::NotReady);
    assert_eq!(problem.message, "Bot 还没起来");

    rig.core
        .answer(Method::GET, &path, Canned(502, "bad gateway".into()));
    act(&rig, AgentModelsAction::OpenAgentModels { bot: bot() });
    let view = wait(&rig, |view| {
        matches!(&view.state, AgentModelsState::Failed { problem } if problem.reason == AgentModelsReason::Transport)
    })
    .await;
    assert_eq!(view.bot, Some(bot()));
}
