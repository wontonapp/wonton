//! 出网代理的设置页和网页局域网端口的开关（ADR-0023）。

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::http::Method;
use wonton_client::{
    Action, CoreError, EgressCurrent, EgressFailure, EgressPathState, EgressProbe, EgressProblem,
    EgressProxyProvider, EgressProxySettings, EgressProxySource, EgressProxyUpdate, EgressRestart,
    LanWebuiOffer, PluginFailure,
};

use super::rig::{Canned, Rig, WAIT, core_error, preview};

const PATH: &str = "/_wonton/api/egress-proxy";

fn now_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
}

fn probed(problem: Option<EgressProblem>) -> Option<EgressProbe> {
    Some(EgressProbe {
        probed_at_ms: now_ms(),
        problem,
    })
}

fn unset() -> EgressProxySettings {
    EgressProxySettings {
        url: None,
        source: EgressProxySource::Unset,
        provider: None,
        plugin_path: None,
        core_path: None,
        host_cidrs: vec!["192.168.0.0/24".to_owned()],
        direct_cidrs: Vec::new(),
        notices: Vec::new(),
        restarts: vec![EgressRestart {
            id: "app.hermes".to_owned(),
            title: "Hermes".to_owned(),
        }],
    }
}

fn configured() -> EgressProxySettings {
    EgressProxySettings {
        url: Some("http://user:***@172.17.0.1:7899".to_owned()),
        source: EgressProxySource::Settings,
        provider: None,
        plugin_path: probed(None),
        core_path: probed(None),
        ..unset()
    }
}

fn available() -> EgressProxySettings {
    EgressProxySettings {
        provider: Some(EgressProxyProvider {
            id: "app.example.proxy".to_owned(),
            title: "Proxy".to_owned(),
        }),
        ..unset()
    }
}

fn plugin_proxy() -> EgressProxySettings {
    EgressProxySettings {
        source: EgressProxySource::Plugin,
        plugin_path: probed(None),
        core_path: probed(None),
        ..available()
    }
}

fn choose_plugin() -> Action {
    Action::Plugins {
        action: wonton_protocol::PluginAction::SaveEgressProxy {
            address: String::new(),
            direct_cidrs: String::new(),
            use_plugin: true,
        },
    }
}

fn ok(settings: &EgressProxySettings) -> Canned {
    Canned(200, serde_json::to_string(settings).unwrap())
}

async fn opened(rig: &Rig, settings: &EgressProxySettings) -> EgressCurrent {
    rig.connected().await;
    rig.core.answer(Method::GET, PATH, ok(settings));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshEgressProxy,
        })
        .unwrap();
    rig.wait_for(|view| view.egress.current.is_some() && !view.egress.loading)
        .await
        .egress
        .current
        .unwrap()
}

async fn sent(rig: &Rig) -> EgressProxyUpdate {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(seen) = rig.core.seen(&Method::PUT, PATH).pop() {
            return serde_json::from_str(&seen.body).unwrap();
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

mod choice;
mod lan_webui;
mod probe;
mod read;
mod refused;
mod save;
