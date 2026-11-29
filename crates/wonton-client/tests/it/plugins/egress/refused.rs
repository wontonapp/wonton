//! 保存被拒：原因留在页面上，下一次确认用核心给的新列表，原来的选择不动。

use super::*;

/// 核心不存连不上的地址；要重启的插件可能变了，下一次确认用新的列表。
#[tokio::test]
async fn a_refused_save_says_why_and_the_next_confirmation_uses_the_new_list() {
    let rig = Rig::new().await;
    opened(&rig, &unset()).await;
    let mut newer = unset();
    newer.restarts.push(EgressRestart {
        id: "app.more".to_owned(),
        title: "More".to_owned(),
    });
    rig.core.answer(
        Method::PUT,
        PATH,
        core_error(422, "egress_proxy_unavailable", "5 秒没响应"),
    );
    rig.core.answer(Method::GET, PATH, ok(&newer));
    let save = || Action::Plugins {
        action: wonton_protocol::PluginAction::SaveEgressProxy {
            address: "http://192.0.2.1:1".to_owned(),
            direct_cidrs: String::new(),
            use_plugin: false,
        },
    };
    rig.app.dispatch(save()).unwrap();
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ConfirmEgressProxy,
        })
        .unwrap();
    let view = rig
        .wait_for(|view| {
            view.egress.save_problem.is_some()
                && view
                    .egress
                    .current
                    .as_ref()
                    .unwrap()
                    .settings
                    .restarts
                    .len()
                    == 2
        })
        .await;
    let problem = view.egress.save_problem.unwrap();
    assert_eq!(problem.reason, PluginFailure::EgressProxyUnavailable);
    assert_eq!(problem.message, "5 秒没响应");
    assert!(!view.egress.saving);

    rig.app.dispatch(save()).unwrap();
    assert_eq!(
        rig.app
            .plugins()
            .egress
            .confirmation
            .unwrap()
            .restarts
            .len(),
        2
    );
}

/// 出口插件还没就绪是单独的类别：壳说“在等”，不说“代理用不了”。
#[tokio::test]
async fn a_waiting_save_failure_has_its_own_kind() {
    let rig = Rig::new().await;
    opened(&rig, &unset()).await;
    rig.core.answer(
        Method::PUT,
        PATH,
        core_error(422, "egress_proxy_waiting", "出口容器还在起"),
    );
    rig.core.answer(Method::GET, PATH, ok(&unset()));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SaveEgressProxy {
                address: "http://192.0.2.1:1".to_owned(),
                direct_cidrs: String::new(),
                use_plugin: false,
            },
        })
        .unwrap();
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ConfirmEgressProxy,
        })
        .unwrap();
    let view = rig
        .wait_for(|view| view.egress.save_problem.is_some())
        .await;
    assert_eq!(
        view.egress.save_problem.unwrap().reason,
        PluginFailure::EgressProxyWaiting
    );
}

#[tokio::test]
async fn a_failed_plugin_save_preserves_the_current_selection_and_reports_the_problem() {
    let rig = Rig::new().await;
    opened(&rig, &available()).await;
    rig.core.answer(
        Method::PUT,
        PATH,
        core_error(404, "not_installed", "插件已卸载"),
    );
    rig.core.answer(Method::GET, PATH, ok(&unset()));
    rig.app.dispatch(choose_plugin()).unwrap();
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ConfirmEgressProxy,
        })
        .unwrap();
    let view = rig
        .wait_for(|view| {
            view.egress.save_problem.is_some()
                && view
                    .egress
                    .current
                    .as_ref()
                    .unwrap()
                    .settings
                    .provider
                    .is_none()
        })
        .await;
    assert!(!view.egress.saving);
    assert!(!view.egress.current.unwrap().use_plugin);
    assert_eq!(
        view.egress.save_problem.unwrap().reason,
        PluginFailure::NotFound
    );
}
