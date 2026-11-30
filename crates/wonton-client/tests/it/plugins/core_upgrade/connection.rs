//! 断连：时限内报重连，到时转不确定；等待者先取到重连，后续报告才能取代快照。

use super::*;

#[tokio::test]
async fn a_lost_connection_is_reconnecting_until_the_limit_then_uncertain_until_the_core_reports() {
    let rig = Rig::new().await;
    reports(&rig, &in_progress(CoreUpgradePhase::Switching, 4));
    rig.connected().await;
    stage(&rig.app, |stage| {
        matches!(stage, CoreUpgradeStage::InProgress { .. })
    })
    .await;

    // watch 只保存最新快照；先挂起等待者，再触发请求，不靠三秒轮询撞上四秒时限。
    let reconnecting = stage(&rig.app, |stage| *stage == CoreUpgradeStage::Reconnecting);
    tokio::pin!(reconnecting);
    assert!(futures_util::poll!(&mut reconnecting).is_pending());
    unreachable(&rig);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshCoreUpgrade { manual: false },
        })
        .unwrap();
    reconnecting.await;
    let view = stage(&rig.app, |stage| {
        matches!(stage, CoreUpgradeStage::Uncertain { .. })
    })
    .await;
    assert_eq!(
        view.core_upgrade.problem, None,
        "连接断开是预料之中的，由阶段说明"
    );

    reports(
        &rig,
        &run(CoreUpgradeRunState::RolledBack {
            problem: problem(CoreUpgradeFailure::Unhealthy),
        }),
    );
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshCoreUpgrade { manual: false },
        })
        .unwrap();
    let view = stage(&rig.app, |stage| {
        matches!(stage, CoreUpgradeStage::RolledBack { .. })
    })
    .await;
    assert_eq!(
        view.core_upgrade.stage,
        CoreUpgradeStage::RolledBack {
            to: version(OLD),
            problem: problem(CoreUpgradeFailure::Unhealthy),
        }
    );
}

#[tokio::test]
async fn a_waiting_observer_sees_reconnecting_before_a_later_report_replaces_it() {
    let rig = Rig::new().await;
    // 关掉升级状态的定时轮询：轮询的 GET 什么时候 settle 不由测试控制，负载下会在
    // 重连发布之后才带回 200（accept 把断连清掉、发布“升级中”），恰好盖住等待者要读的值。
    // 场景里每次状态变化都由测试自己发起。
    rig.app.stop_periodic_checks();
    // 剩余时限 600 秒：时限必须长过整个测试。机器负载下测试的临界段可能超过 4 秒，
    // 真实时限一过，产品就按 ADR-0025 从“升级中”直接给出“不确定”，重连中不会再出现，
    // 场景的前提（断连发生在时限内）不成立。时限穿越本身由
    // a_lost_connection_is_reconnecting… 覆盖。
    reports(&rig, &in_progress(CoreUpgradePhase::Switching, 600));
    rig.connected().await;
    stage(&rig.app, |stage| {
        matches!(stage, CoreUpgradeStage::InProgress { .. })
    })
    .await;

    // 按住升级状态的 GET：这段里除测试自己发起的两个 check 请求外，不许任何请求 settle，
    // 否则它带回的报告会盖掉重连阶段（如断连后补取的 GET 带 200 回来，accept 把断连清掉、发布“升级中”）。
    rig.core.hold(Method::GET, PATH);

    let published = rig.app.subscribe_plugins();
    published.next().await.unwrap();
    // 观察者按壳的方式等待：真实任务、真实 waker，发布即唤醒并取值。
    let app = Arc::clone(&rig.app);
    let waiting =
        tokio::spawn(
            async move { stage(&app, |stage| *stage == CoreUpgradeStage::Reconnecting).await },
        );
    tokio::task::yield_now().await;

    unreachable(&rig);
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshCoreUpgrade { manual: false },
        })
        .unwrap();
    // 等待者取到重连阶段才算数；后续报告只能在这之后取代快照。
    let seen = waiting.await.expect("观察者任务没有结束").core_upgrade;

    reports(
        &rig,
        &run(CoreUpgradeRunState::Unknown {
            problem: problem(CoreUpgradeFailure::UpdaterFailed),
        }),
    );
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshCoreUpgrade { manual: false },
        })
        .unwrap();
    let later = async {
        loop {
            let view = published.next().await.expect("插件订阅提前结束");
            if matches!(view.core_upgrade.stage, CoreUpgradeStage::Uncertain { .. }) {
                return view;
            }
        }
    };
    tokio::pin!(later);
    let deadline = std::time::Instant::now() + WAIT;
    let view = loop {
        if let std::task::Poll::Ready(view) = futures_util::poll!(&mut later) {
            break view;
        }
        assert!(std::time::Instant::now() < deadline);
        tokio::task::yield_now().await;
    };
    // 快照已经被后续报告取代，等待者拿到的仍是重连中。
    assert_eq!(
        seen.stage,
        CoreUpgradeStage::Reconnecting,
        "后续报告取代当前值前，等待者必须先收到重连阶段"
    );
    assert_eq!(
        view.core_upgrade.stage,
        CoreUpgradeStage::Uncertain {
            problem: problem(CoreUpgradeFailure::UpdaterFailed),
        }
    );
}
