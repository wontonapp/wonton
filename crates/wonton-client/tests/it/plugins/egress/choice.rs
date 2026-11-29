//! 选装了的代理插件、在手动和插件之间切换；地址来自环境变量时锁住。

use super::*;

#[tokio::test]
async fn selecting_an_installed_proxy_requires_confirmation_and_can_be_dismissed() {
    let rig = Rig::new().await;
    let current = opened(&rig, &available()).await;
    assert!(!current.use_plugin);
    assert!(current.settings.provider.is_some());
    rig.app.dispatch(choose_plugin()).unwrap();
    let confirmation = rig.app.plugins().egress.confirmation.unwrap();
    assert!(!confirmation.cancelling);
    assert_eq!(confirmation.restarts, available().restarts);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::DismissEgressConfirmation,
        })
        .unwrap();
    assert!(rig.app.plugins().egress.confirmation.is_none());
    assert!(rig.core.seen(&Method::PUT, PATH).is_empty());
    assert!(!rig.app.plugins().egress.current.unwrap().use_plugin);

    rig.core.answer(Method::PUT, PATH, ok(&plugin_proxy()));
    rig.app.dispatch(choose_plugin()).unwrap();
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ConfirmEgressProxy,
        })
        .unwrap();
    let update = sent(&rig).await;
    assert!(update.use_plugin);
    assert_eq!(update.url, None);
    assert_eq!(update.restarts, ["app.hermes"]);
    let view = rig
        .wait_for(|view| !view.egress.saving && view.egress.current.as_ref().unwrap().use_plugin)
        .await;
    let current = view.egress.current.unwrap();
    assert!(current.address.is_empty());
    assert_eq!(current.plugin_path, Some(EgressPathState::Reachable));
}

#[tokio::test]
async fn switching_manual_and_plugin_proxies_never_requests_plugin_restarts() {
    let rig = Rig::new().await;
    let manual = EgressProxySettings {
        provider: available().provider,
        ..configured()
    };
    opened(&rig, &manual).await;
    rig.core.answer(Method::PUT, PATH, ok(&plugin_proxy()));
    rig.app.dispatch(choose_plugin()).unwrap();
    assert!(rig.app.plugins().egress.confirmation.is_none());
    let update = sent(&rig).await;
    assert!(update.use_plugin);
    assert!(update.restarts.is_empty());
    rig.wait_for(|view| !view.egress.saving && view.egress.current.as_ref().unwrap().use_plugin)
        .await;

    rig.core.answer(Method::PUT, PATH, ok(&manual));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SaveEgressProxy {
                address: manual.url.clone().unwrap(),
                direct_cidrs: String::new(),
                use_plugin: false,
            },
        })
        .unwrap();
    rig.wait_for(|view| !view.egress.saving && !view.egress.current.as_ref().unwrap().use_plugin)
        .await;
    assert!(rig.app.plugins().egress.confirmation.is_none());
    let updates = rig.core.seen(&Method::PUT, PATH);
    assert_eq!(updates.len(), 2);
    let update: EgressProxyUpdate = serde_json::from_str(&updates[1].body).unwrap();
    assert!(!update.use_plugin);
    assert_eq!(update.url, manual.url);
    assert!(update.restarts.is_empty());
}

#[tokio::test]
async fn cancelling_the_plugin_proxy_requires_restart_confirmation() {
    let rig = Rig::new().await;
    opened(&rig, &plugin_proxy()).await;
    rig.core.answer(Method::PUT, PATH, ok(&available()));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SaveEgressProxy {
                address: String::new(),
                direct_cidrs: String::new(),
                use_plugin: false,
            },
        })
        .unwrap();
    assert!(rig.app.plugins().egress.confirmation.unwrap().cancelling);
    assert!(rig.core.seen(&Method::PUT, PATH).is_empty());
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ConfirmEgressProxy,
        })
        .unwrap();
    let update = sent(&rig).await;
    assert!(!update.use_plugin);
    assert_eq!(update.url, None);
    assert_eq!(update.restarts, ["app.hermes"]);
    let view = rig
        .wait_for(|view| !view.egress.saving && !view.egress.current.as_ref().unwrap().use_plugin)
        .await;
    assert_eq!(view.egress.current.unwrap().plugin_path, None);
}

#[tokio::test]
async fn invalid_plugin_choices_never_discard_an_address_or_send_a_request() {
    let rig = Rig::new().await;
    opened(&rig, &unset()).await;
    assert!(matches!(
        rig.app.dispatch(choose_plugin()),
        Err(CoreError::NotReady { .. })
    ));
    assert!(rig.app.plugins().egress.confirmation.is_none());
    assert!(rig.core.seen(&Method::PUT, PATH).is_empty());

    rig.core.answer(Method::GET, PATH, ok(&available()));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshEgressProxy,
        })
        .unwrap();
    rig.wait_for(|view| {
        view.egress
            .current
            .as_ref()
            .unwrap()
            .settings
            .provider
            .is_some()
    })
    .await;
    assert!(matches!(
        rig.app.dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SaveEgressProxy {
                address: "http://192.0.2.10:7890".to_owned(),
                direct_cidrs: String::new(),
                use_plugin: true,
            },
        }),
        Err(CoreError::InvalidInput { .. })
    ));
    assert!(rig.app.plugins().egress.confirmation.is_none());
    assert!(rig.core.seen(&Method::PUT, PATH).is_empty());
}

#[tokio::test]
async fn environment_proxy_selection_is_locked_but_ranges_can_change() {
    let rig = Rig::new().await;
    let settings = EgressProxySettings {
        source: EgressProxySource::Env,
        provider: available().provider,
        ..configured()
    };
    let current = opened(&rig, &settings).await;
    assert!(current.address_locked);
    assert!(matches!(
        rig.app.dispatch(choose_plugin()),
        Err(CoreError::InvalidInput { .. })
    ));
    assert!(rig.core.seen(&Method::PUT, PATH).is_empty());
    rig.core.answer(Method::PUT, PATH, ok(&settings));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SaveEgressProxy {
                address: current.address,
                direct_cidrs: "100.64.0.0/10".to_owned(),
                use_plugin: false,
            },
        })
        .unwrap();
    let update = sent(&rig).await;
    assert_eq!(update.direct_cidrs, ["100.64.0.0/10"]);
    assert!(!update.use_plugin);
}
