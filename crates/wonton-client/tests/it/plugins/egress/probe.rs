//! 两条路径的探测结果：先给上次的、后台刷新，阻塞和不确定分开。

use super::*;

#[tokio::test]
async fn a_blocking_failure_and_an_uncertain_one_read_differently() {
    let rig = Rig::new().await;
    let problem = |reason, message: &str| {
        probed(Some(EgressProblem {
            reason,
            message: message.to_owned(),
        }))
    };
    let current = opened(
        &rig,
        &EgressProxySettings {
            plugin_path: problem(EgressFailure::ProxyUnreachable, "连接被拒绝"),
            core_path: problem(EgressFailure::UpstreamFailed, "代理连不上外面"),
            source: EgressProxySource::Env,
            ..configured()
        },
    )
    .await;
    assert_eq!(
        current.plugin_path,
        Some(EgressPathState::Failed {
            message: "连接被拒绝".to_owned()
        })
    );
    assert_eq!(
        current.core_path,
        Some(EgressPathState::Uncertain {
            message: "代理连不上外面".to_owned()
        })
    );
    assert!(current.address_locked, "地址来自环境变量，这里改不了");
}

/// 代理插件还没就绪（还在装、出口容器还在起）：是不确定，不是坏（#681）。
#[tokio::test]
async fn a_plugin_that_is_not_ready_yet_is_uncertain() {
    let rig = Rig::new().await;
    let current = opened(
        &rig,
        &EgressProxySettings {
            plugin_path: probed(Some(EgressProblem {
                reason: EgressFailure::Waiting,
                message: "出口容器还在起".to_owned(),
            })),
            ..configured()
        },
    )
    .await;
    assert_eq!(
        current.plugin_path,
        Some(EgressPathState::Uncertain {
            message: "出口容器还在起".to_owned()
        })
    );
}

/// 核心先给上次的结果、在后台再测（ADR-0023），新结果不用主人刷新就到。
#[tokio::test]
async fn an_old_probe_is_replaced_by_the_new_result_without_a_refresh() {
    let rig = Rig::new().await;
    let current = opened(
        &rig,
        &EgressProxySettings {
            plugin_path: None,
            core_path: None,
            ..configured()
        },
    )
    .await;
    assert_eq!(current.plugin_path, Some(EgressPathState::Probing));
    rig.core.answer(Method::GET, PATH, ok(&configured()));
    let view = rig
        .wait_for(|view| {
            view.egress.current.as_ref().unwrap().plugin_path == Some(EgressPathState::Reachable)
        })
        .await;
    assert!(view.egress.load_problem.is_none());
}

#[tokio::test]
async fn plugin_paths_follow_unsettled_probes_and_keep_failures_visible() {
    let rig = Rig::new().await;
    let settings = EgressProxySettings {
        plugin_path: None,
        core_path: None,
        ..plugin_proxy()
    };
    let current = opened(&rig, &settings).await;
    assert!(current.use_plugin);
    assert_eq!(current.plugin_path, Some(EgressPathState::Probing));
    assert_eq!(current.core_path, Some(EgressPathState::Probing));
    let failed = EgressProxySettings {
        plugin_path: probed(Some(EgressProblem {
            reason: EgressFailure::ProxyUnreachable,
            message: "代理插件未运行".to_owned(),
        })),
        core_path: probed(Some(EgressProblem {
            reason: EgressFailure::UpstreamFailed,
            message: "上游不可用".to_owned(),
        })),
        ..plugin_proxy()
    };
    rig.core.answer(Method::GET, PATH, ok(&failed));
    let view = rig
        .wait_for(|view| {
            matches!(
                view.egress.current.as_ref().unwrap().plugin_path,
                Some(EgressPathState::Failed { .. })
            )
        })
        .await;
    let current = view.egress.current.unwrap();
    assert!(current.use_plugin);
    assert!(matches!(
        current.core_path,
        Some(EgressPathState::Uncertain { .. })
    ));
    assert_eq!(current.settings.url, None);
}

#[tokio::test]
async fn saving_a_plugin_proxy_follows_probes_until_the_new_result_arrives() {
    let rig = Rig::new().await;
    opened(&rig, &available()).await;
    rig.core.answer(
        Method::PUT,
        PATH,
        ok(&EgressProxySettings {
            plugin_path: None,
            core_path: None,
            ..plugin_proxy()
        }),
    );
    rig.core
        .answer_always(Method::GET, PATH, ok(&plugin_proxy()));
    rig.app.dispatch(choose_plugin()).unwrap();
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ConfirmEgressProxy,
        })
        .unwrap();
    rig.wait_for(|view| {
        let current = view.egress.current.as_ref().unwrap();
        !view.egress.saving
            && current.use_plugin
            && current.plugin_path == Some(EgressPathState::Reachable)
    })
    .await;
    assert!(rig.core.seen(&Method::GET, PATH).len() >= 2);
}

#[tokio::test]
async fn an_old_plugin_probe_is_refreshed_even_without_a_proxy_url() {
    let rig = Rig::new().await;
    let stale = EgressProxySettings {
        plugin_path: Some(EgressProbe {
            probed_at_ms: 0,
            problem: Some(EgressProblem {
                reason: EgressFailure::ProxyUnreachable,
                message: "代理插件未运行".to_owned(),
            }),
        }),
        ..plugin_proxy()
    };
    let current = opened(&rig, &stale).await;
    assert!(matches!(
        current.plugin_path,
        Some(EgressPathState::Failed { .. })
    ));
    rig.core
        .answer_always(Method::GET, PATH, ok(&plugin_proxy()));
    rig.wait_for(|view| {
        view.egress.current.as_ref().unwrap().plugin_path == Some(EgressPathState::Reachable)
    })
    .await;
}
