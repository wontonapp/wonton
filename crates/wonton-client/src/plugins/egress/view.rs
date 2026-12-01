//! 设置和探测结果转成给 App 的视图。

use wonton_protocol::{
    EgressCurrent, EgressFailure, EgressPathState, EgressProbe, EgressProxySettings,
    EgressProxySource,
};

use super::probe::configured;

pub(super) fn current_of(settings: EgressProxySettings) -> EgressCurrent {
    let configured = configured(&settings);
    EgressCurrent {
        address: settings.url.clone().unwrap_or_default(),
        address_locked: settings.source == EgressProxySource::Env,
        use_plugin: settings.source == EgressProxySource::Plugin,
        direct_cidrs: settings.direct_cidrs.join(", "),
        plugin_path: configured.then(|| path_state(settings.plugin_path.as_ref())),
        core_path: configured.then(|| path_state(settings.core_path.as_ref())),
        settings,
    }
}

fn path_state(probe: Option<&EgressProbe>) -> EgressPathState {
    let Some(probe) = probe else {
        return EgressPathState::Probing;
    };
    let Some(problem) = &probe.problem else {
        return EgressPathState::Reachable;
    };
    let message = problem.message.clone();
    match problem.reason {
        EgressFailure::RelayFailed
        | EgressFailure::ProxyUnreachable
        | EgressFailure::ProxyRejected => EgressPathState::Failed { message },
        // 还没就绪、代理连不上外面：都还没到能说失败的时候。
        EgressFailure::Waiting | EgressFailure::UpstreamFailed | EgressFailure::Other => {
            EgressPathState::Uncertain { message }
        }
    }
}
