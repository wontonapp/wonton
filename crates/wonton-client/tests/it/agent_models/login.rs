//! 登录：设备码自己轮询到批准，浏览器授权交回回跳网址换凭据，关页面或回跳不对时取消会话。

use axum::http::Method;
use serde_json::{Value, json};
use wonton_client::{
    AgentModelsAction, AgentModelsReason, LoginState, ModelListState, ModelLoginBrowser,
};
use wonton_protocol::{
    MODEL_LOGIN_REDIRECT_URI, agent_model_list_path, agent_model_login_finish_path,
    agent_model_login_path, agent_model_login_start_path, agent_models_path,
};

use crate::plugins::rig::Canned;
use crate::plugins::rig::WAIT;

use super::common::*;

/// 设备码登录：打开插件给的网址、显示码，自己轮询，批准了就收起登录、取出模型。
#[tokio::test]
async fn a_device_login_polls_until_approved() {
    let rig = opened(false).await;
    act(
        &rig,
        AgentModelsAction::OpenModelProvider {
            provider: "nous".into(),
        },
    );
    let login = json!({
        "session": SESSION, "url": "https://portal.example/device?code=WXYZ",
        "code": "WXYZ", "expires_in": 600, "interval": 1,
    });
    let start = agent_model_login_start_path(PLUGIN, BOT, "nous");
    rig.core.answer(Method::POST, &start, ok(login));
    let poll = agent_model_login_path(PLUGIN, BOT, SESSION);
    rig.core
        .answer(Method::GET, &poll, ok(json!({"state": "pending"})));
    rig.core
        .answer(Method::GET, &poll, ok(json!({"state": "approved"})));
    let mut connected = catalog(false);
    connected["providers"][1]["connected"] = true.into();
    rig.core
        .answer_always(Method::GET, &agent_models_path(PLUGIN, BOT), ok(connected));
    // 轮询期间目录可能已被别的刷新取到“已接好”，模型会先取一次；批准后再取也要有。
    rig.core.answer_always(
        Method::GET,
        &agent_model_list_path(PLUGIN, BOT, "nous"),
        models(),
    );
    act(&rig, AgentModelsAction::StartModelLogin);

    let view = wait(&rig, |view| {
        view.provider
            .as_ref()
            .is_some_and(|page| page.login.is_some())
    })
    .await;
    let progress = view.provider.unwrap().login.unwrap();
    assert_eq!(progress.browser, ModelLoginBrowser::Page);
    assert_eq!(progress.code.as_deref(), Some("WXYZ"));
    let start_body: Value =
        serde_json::from_str(&rig.core.seen(&Method::POST, &start)[0].body).unwrap();
    assert_eq!(start_body, json!({}));

    let view = wait(&rig, |view| {
        view.provider.as_ref().is_some_and(|page| {
            page.login.is_none() && matches!(page.models, ModelListState::Ready { .. })
        })
    })
    .await;
    let page = view.provider.unwrap();
    assert!(page.row.connected);
    assert_eq!(page.login_outcome, None);
    assert_eq!(rig.core.seen(&Method::GET, &poll).len(), 2);
}

/// 浏览器授权：开始时带上 App 的回跳地址，壳交回回跳网址后由插件换凭据；对方拒绝时如实显示。
#[tokio::test]
async fn a_browser_login_finishes_with_the_callback_url() {
    let rig = browser_login_started().await;

    let finish = agent_model_login_finish_path(PLUGIN, BOT, SESSION);
    rig.core.answer(
        Method::POST,
        &finish,
        ok(json!({"state": "denied", "message": "你拒绝了授权"})),
    );
    let callback = format!("{MODEL_LOGIN_REDIRECT_URI}?code=abc&state=s1");
    act(
        &rig,
        AgentModelsAction::FinishModelLogin {
            callback_url: callback.clone(),
        },
    );
    let view = wait(&rig, |view| {
        view.provider
            .as_ref()
            .is_some_and(|page| page.login_outcome.is_some())
    })
    .await;
    let page = view.provider.unwrap();
    assert!(page.login.is_none());
    assert_eq!(page.login_outcome.unwrap().state, LoginState::Denied);
    let body: Value = serde_json::from_str(&rig.core.seen(&Method::POST, &finish)[0].body).unwrap();
    assert_eq!(body["callback_url"], callback);
}

/// 关掉这家就取消登录：页面马上收起，插件那边的会话也取消掉。
#[tokio::test]
async fn closing_the_provider_cancels_its_login() {
    let rig = opened(false).await;
    act(
        &rig,
        AgentModelsAction::OpenModelProvider {
            provider: "nous".into(),
        },
    );
    rig.core.answer(
        Method::POST,
        &agent_model_login_start_path(PLUGIN, BOT, "nous"),
        ok(json!({
            "session": SESSION, "url": "https://portal.example/device",
            "code": "WXYZ", "expires_in": 600, "interval": 30,
        })),
    );
    act(&rig, AgentModelsAction::StartModelLogin);
    wait(&rig, |view| {
        view.provider
            .as_ref()
            .is_some_and(|page| page.login.is_some())
    })
    .await;
    let cancel = agent_model_login_path(PLUGIN, BOT, SESSION);
    rig.core
        .answer(Method::DELETE, &cancel, Canned(204, String::new()));
    act(&rig, AgentModelsAction::CloseModelProvider);
    assert!(rig.app.agent_models().provider.is_none());
    let deadline = tokio::time::Instant::now() + WAIT;
    while rig.core.seen(&Method::DELETE, &cancel).is_empty() {
        assert!(tokio::time::Instant::now() < deadline, "没有取消登录");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

/// 插件给的登录网址不是 https 时不交给 App 内的浏览器。
#[tokio::test]
async fn a_login_url_that_is_not_https_is_refused() {
    let rig = opened(false).await;
    act(
        &rig,
        AgentModelsAction::OpenModelProvider {
            provider: "nous".into(),
        },
    );
    rig.core.answer(
        Method::POST,
        &agent_model_login_start_path(PLUGIN, BOT, "nous"),
        ok(json!({
            "session": SESSION, "url": "javascript:alert(1)",
            "expires_in": 600, "interval": 1,
        })),
    );
    act(&rig, AgentModelsAction::StartModelLogin);
    let view = wait(&rig, |view| view.action_problem.is_some()).await;
    assert_eq!(
        view.action_problem.unwrap().reason,
        AgentModelsReason::Protocol
    );
    assert!(view.provider.unwrap().login.is_none());
}

/// 回跳带回来的 `state` 不是这次授权网址里的（别处发起的授权），或者根本不是 App 的回跳地址：不交给插件换凭据，
/// 这次登录作废、在插件那边取消，页面如实说失败。
#[tokio::test]
async fn a_callback_from_another_sign_in_is_not_handed_to_the_plugin() {
    for callback in [
        format!("{MODEL_LOGIN_REDIRECT_URI}?code=abc&state=other"),
        format!("{MODEL_LOGIN_REDIRECT_URI}?code=abc"),
        "wonton://model-loginx?code=abc&state=s1".to_owned(),
    ] {
        let rig = browser_login_started().await;
        act(
            &rig,
            AgentModelsAction::FinishModelLogin {
                callback_url: callback.clone(),
            },
        );
        let view = wait(&rig, |view| {
            view.provider
                .as_ref()
                .is_some_and(|page| page.login_outcome.is_some())
        })
        .await;
        let page = view.provider.unwrap();
        assert!(page.login.is_none(), "{callback}");
        assert_eq!(page.login_outcome.unwrap().state, LoginState::Failed);
        let finish = agent_model_login_finish_path(PLUGIN, BOT, SESSION);
        assert!(
            rig.core.seen(&Method::POST, &finish).is_empty(),
            "{callback}"
        );
        let cancel = agent_model_login_path(PLUGIN, BOT, SESSION);
        // 取消在后台发，页面不会再变：直接看假核心收没收到。
        let cancelled = async {
            while rig.core.seen(&Method::DELETE, &cancel).is_empty() {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        };
        tokio::time::timeout(WAIT, cancelled)
            .await
            .expect("没有在插件那边取消这次登录");
    }
}
