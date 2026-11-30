//! 升级器被杀（宿主重启、同一阶段反复起不来）：按状态文件接着做；同一阶段起满 3 次按超时处理。

use wonton_protocol::{CoreUpgradeFailure as Failure, CoreUpgradePhase as Phase};

use super::super::fake_host::NEW;
use super::super::state::{self, MAX_UPDATER_STARTS, Outcome};
use super::common::*;
use crate::l10n;

/// 宿主重启、升级器被杀后，Docker 把它拉起来，它按状态文件接着做。
#[tokio::test]
async fn an_updater_killed_midway_continues_from_the_state_file() {
    for stall in [
        format!("run wonton-updater-images {NEW}"),
        "stop wonton-core".to_owned(),
        format!("run wonton-updater-init {NEW}"),
        format!("up {NEW}"),
    ] {
        let s = scene();
        s.host.world().stall_at = Some(stall.clone());
        s.run_until_killed().await;
        assert_eq!(s.state().result, None, "停在 {stall}");

        s.run().await;
        let end = s.state();
        assert_eq!(end.result, Some(Outcome::Completed), "停在 {stall}");
        assert_eq!(s.host.core_image(), NEW, "停在 {stall}");
    }
}

/// `observing` 重启后先 `up` 再观察满 3 分钟，时限不重新计时。
#[tokio::test]
async fn an_updater_killed_while_observing_brings_services_up_and_observes_again() {
    let s = scene();
    s.run().await;
    let mut observing = s.state();
    observing.result = None;
    observing.enter(
        Phase::Observing,
        s.host.now.load(std::sync::atomic::Ordering::SeqCst),
    );
    state::save(&s.layout.state_path(), &observing, &langs()).unwrap();
    s.host.world().log.clear();
    let before = s.host.now.load(std::sync::atomic::Ordering::SeqCst);

    s.run().await;

    assert!(s.host.did(&format!("up {NEW}")));
    assert!(s.host.now.load(std::sync::atomic::Ordering::SeqCst) - before >= 180);
    assert_eq!(s.state().result, Some(Outcome::Completed));
    assert_eq!(
        s.state().observing_started_at,
        observing.observing_started_at
    );
}

/// 同一阶段升级器最多启动 3 次，超过按这个阶段超时处理。
#[tokio::test]
async fn an_updater_that_keeps_crashing_gives_up_on_the_phase() {
    let s = scene();
    s.host.world().stall_at = Some(format!("up {NEW}"));
    s.run_until_killed().await;
    let mut crashing = s.state();
    assert_eq!(crashing.phase, Phase::Starting);
    crashing.updater_starts = MAX_UPDATER_STARTS;
    state::save(&s.layout.state_path(), &crashing, &langs()).unwrap();

    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::RolledBack));
    let problem = end.problem.unwrap();
    assert_eq!(problem.reason, Failure::UpdaterFailed);
    assert!(
        problem
            .message
            .contains(&l10n::text(&langs(), "upgrade-updater-crashed", &[])),
        "{}",
        problem.message
    );
}
