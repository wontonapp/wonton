//! 共享夹具：升级状态、核心应答、阶段等待。

use std::sync::Arc;

use axum::http::Method;
use wonton_client::{
    ClientCore, CoreUpgradeCheck, CoreUpgradeCompat, CoreUpgradeFailure, CoreUpgradeOffer,
    CoreUpgradePhase, CoreUpgradeProblem, CoreUpgradeRun, CoreUpgradeRunState, CoreUpgradeStage,
    CoreUpgradeStatus, CoreUpgradeTarget, CoreVersion, PluginsViewModel,
};

use super::super::rig::{Canned, Rig, WAIT};

pub(super) const PATH: &str = "/_wonton/api/core/upgrade";
pub(super) const CHECK_PATH: &str = "/_wonton/api/core/upgrade/check";
pub(super) const OLD: &str = "sha256:old";
pub(super) const NEW: &str = "sha256:new";

pub(super) type Wanted = fn(&CoreUpgradeStage) -> bool;

pub(super) fn version(digest: &str) -> CoreVersion {
    CoreVersion {
        version: Some(digest.replace("sha256:", "v")),
        digest: Some(digest.to_owned()),
    }
}

pub(super) fn problem(reason: CoreUpgradeFailure) -> CoreUpgradeProblem {
    CoreUpgradeProblem {
        reason,
        message: "核心写的原因".to_owned(),
    }
}

pub(super) fn offer(digest: &str) -> CoreUpgradeCheck {
    CoreUpgradeCheck::Ready {
        offer: CoreUpgradeOffer {
            digest: digest.to_owned(),
            version: Some("0.4.0".to_owned()),
            migrates: Vec::new(),
            compat: CoreUpgradeCompat::Unavailable,
        },
    }
}

pub(super) fn idle(check: CoreUpgradeCheck) -> CoreUpgradeStatus {
    CoreUpgradeStatus {
        current: version(OLD),
        channel: Some("stable".to_owned()),
        check,
        run: None,
    }
}

/// 从 `OLD` 升到 `NEW` 这次升级的状态。发起之前的检查结果还留着，核心就是这样报的。
pub(super) fn run(state: CoreUpgradeRunState) -> CoreUpgradeStatus {
    CoreUpgradeStatus {
        run: Some(CoreUpgradeRun {
            id: "u1".to_owned(),
            from: version(OLD),
            to: CoreUpgradeTarget {
                digest: NEW.to_owned(),
                version: Some("0.4.0".to_owned()),
            },
            state,
        }),
        ..idle(offer(NEW))
    }
}

pub(super) fn in_progress(phase: CoreUpgradePhase, remaining_secs: u64) -> CoreUpgradeStatus {
    run(CoreUpgradeRunState::InProgress {
        phase,
        remaining_secs,
    })
}

pub(super) fn ok(status: &CoreUpgradeStatus) -> Canned {
    Canned(200, serde_json::to_string(status).unwrap())
}

/// 核心一直这样报，直到下一次调用这个函数。
pub(super) fn reports(rig: &Rig, status: &CoreUpgradeStatus) {
    rig.core.answer_always(Method::GET, PATH, ok(status));
    rig.core.answer_always(Method::POST, CHECK_PATH, ok(status));
}

/// 本地代理连不上隧道时回没有错误体的 502。
pub(super) fn unreachable(rig: &Rig) {
    rig.core
        .answer_always(Method::GET, PATH, Canned(502, String::new()));
    rig.core
        .answer_always(Method::POST, CHECK_PATH, Canned(502, String::new()));
}

pub(super) async fn stage(app: &Arc<ClientCore>, wanted: Wanted) -> PluginsViewModel {
    let updates = app.subscribe_plugins();
    tokio::time::timeout(WAIT, async {
        loop {
            let view = updates.next().await.expect("插件订阅提前结束");
            if wanted(&view.core_upgrade.stage) {
                return view;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("等待升级阶段超时：{:?}", app.plugins().core_upgrade))
}
