//! 保存地址：先确认再改，只有第一次设置要重启插件。

use super::*;

#[tokio::test]
async fn the_first_proxy_restarts_plugins_only_after_the_owner_confirms() {
    let rig = Rig::new().await;
    opened(&rig, &unset()).await;
    let save = || Action::Plugins {
        action: wonton_protocol::PluginAction::SaveEgressProxy {
            address: " http://172.17.0.1:7899 ".to_owned(),
            direct_cidrs: "100.64.0.0/10, 10.1.0.0/16\n".to_owned(),
            use_plugin: false,
        },
    };

    rig.app.dispatch(save()).unwrap();
    let confirmation = rig.app.plugins().egress.confirmation.unwrap();
    assert_eq!(confirmation.restarts[0].title, "Hermes");
    assert!(!confirmation.cancelling);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::DismissEgressConfirmation,
        })
        .unwrap();
    assert!(rig.app.plugins().egress.confirmation.is_none());
    assert!(
        rig.core.seen(&Method::PUT, PATH).is_empty(),
        "没确认就什么都不改"
    );

    rig.core.answer(Method::PUT, PATH, ok(&configured()));
    rig.app.dispatch(save()).unwrap();
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ConfirmEgressProxy,
        })
        .unwrap();
    assert_eq!(
        sent(&rig).await,
        EgressProxyUpdate {
            url: Some("http://172.17.0.1:7899".to_owned()),
            direct_cidrs: vec!["100.64.0.0/10".to_owned(), "10.1.0.0/16".to_owned()],
            restarts: vec!["app.hermes".to_owned()],
            use_plugin: false,
        }
    );
    let view = rig
        .wait_for(|view| {
            !view.egress.saving && view.egress.current.as_ref().unwrap().settings.url.is_some()
        })
        .await;
    let current = view.egress.current.unwrap();
    assert_eq!(current.plugin_path, Some(EgressPathState::Reachable));
    assert_eq!(current.address, "http://user:***@172.17.0.1:7899");
}

#[tokio::test]
async fn changing_the_address_or_only_the_ranges_restarts_nothing() {
    let rig = Rig::new().await;
    let shown = opened(&rig, &configured()).await;
    rig.core.answer(Method::PUT, PATH, ok(&configured()));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SaveEgressProxy {
                address: shown.address.clone(),
                direct_cidrs: "100.64.0.0/10".to_owned(),
                use_plugin: false,
            },
        })
        .unwrap();
    assert!(rig.app.plugins().egress.confirmation.is_none());
    let update = sent(&rig).await;
    assert_eq!(update.url, Some(shown.address), "打码地址原样带回表示不改");
    assert!(update.restarts.is_empty());
}

#[tokio::test]
async fn cancelling_the_proxy_is_confirmed_and_sends_no_address() {
    let rig = Rig::new().await;
    opened(&rig, &configured()).await;
    rig.core.answer(Method::PUT, PATH, ok(&unset()));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::SaveEgressProxy {
                address: "  ".to_owned(),
                direct_cidrs: String::new(),
                use_plugin: false,
            },
        })
        .unwrap();
    assert!(rig.app.plugins().egress.confirmation.unwrap().cancelling);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::ConfirmEgressProxy,
        })
        .unwrap();
    let update = sent(&rig).await;
    assert_eq!(update.url, None);
    assert_eq!(update.restarts, ["app.hermes"]);
}
