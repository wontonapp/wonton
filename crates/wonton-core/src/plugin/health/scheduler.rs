//! 健康检查的等待循环：单个目标、多依赖一起等，到时限就把没满足的逐个报出来。

use std::time::Duration;

use tokio::time::{Instant, sleep};

use super::super::compose::DependCondition;
use super::super::docker::Engine;
use super::super::health_gate::Wait;
use super::super::languages::Languages;
use super::classify::{HealthError, Observation, Readiness, Target};
use super::probe::{Probe, WebuiHealth, observe};
use super::report::{
    LOG_LINES, failure_error, last_state, probe_block, timeout_head, traced, waited, with_log_tail,
};
use crate::http::HttpClient;

pub(super) const POLL: Duration = Duration::from_millis(500);

pub(in crate::plugin) async fn wait_for(
    engine: &Engine,
    http: &HttpClient,
    container: &str,
    target: Target,
    webui_health: Option<&WebuiHealth>,
    wait: Wait,
    langs: &Languages,
) -> Result<Readiness, HealthError> {
    let mut running_since: Option<Instant> = None;
    loop {
        let (state, probes, probed) = match observe(
            engine,
            http,
            container,
            target,
            webui_health,
            &mut running_since,
            langs,
        )
        .await
        {
            Ok(Observation::Done(readiness)) => return Ok(readiness),
            Ok(Observation::Waiting {
                state,
                probes,
                probed,
            }) => (state, probes, probed),
            Err(failure) => return Err(failure_error(engine, container, failure, langs).await),
        };
        if Instant::now() >= wait.at {
            let logs = traced(container, engine.logs_tail(container, LOG_LINES).await);
            let pending = match webui_health.filter(|_| probed) {
                Some(webui) => webui.endpoint.url(&webui.path),
                None => crate::l10n::text(langs, "plugin-settings-health-target", &[]),
            };
            return Err(HealthError::Timeout(with_log_tail(
                timeout_head(
                    langs,
                    wait,
                    crate::l10n::text(
                        langs,
                        "plugin-settings-health-container",
                        &[("container", container.into())],
                    ),
                    pending,
                    waited(wait.started),
                    last_state(langs, container, &state),
                ),
                probe_block(&probes, langs),
                &logs,
                langs,
            )));
        }
        sleep(POLL).await;
    }
}

/// 一起等一组 `depends_on`：每一轮把还没满足的都看一遍，任何一个失败就立即报它（容器名、退出码、日志），
/// 不再等其余依赖到超时。超时时逐个报还没满足的（谁在等、等谁、各自最后看到的状态），不抽一个走。
pub(in crate::plugin) async fn wait_for_all(
    engine: &Engine,
    http: &HttpClient,
    deps: &[(String, DependCondition)],
    webui: Option<(&str, &WebuiHealth)>,
    waiting: &str,
    wait: Wait,
    langs: &Languages,
) -> Result<(), HealthError> {
    let mut pending: Vec<Pending> = deps
        .iter()
        .map(|(name, condition)| Pending {
            name,
            condition: *condition,
            state: String::new(),
            probes: Vec::new(),
        })
        .collect();
    while !pending.is_empty() {
        let mut index = 0;
        while index < pending.len() {
            let dep = &mut pending[index];
            let mut running_since = None;
            let target = Target::Depend(dep.condition);
            match observe(
                engine,
                http,
                dep.name,
                target,
                webui
                    .filter(|(name, _)| *name == dep.name)
                    .map(|(_, probe)| probe),
                &mut running_since,
                langs,
            )
            .await
            {
                Ok(Observation::Done(_)) => {
                    pending.remove(index);
                }
                Ok(Observation::Waiting { state, probes, .. }) => {
                    dep.state = state;
                    dep.probes = probes;
                    index += 1;
                }
                Err(failure) => return Err(failure_error(engine, dep.name, failure, langs).await),
            }
        }
        if pending.is_empty() {
            return Ok(());
        }
        if Instant::now() >= wait.at {
            // 每个还没就绪的依赖各带一条它自己最后的状态，别把某个依赖的状态标成等它的容器的。
            let first = &pending[0];
            let separator = crate::l10n::text(langs, "plugin-settings-health-list-separator", &[]);
            let names = pending
                .iter()
                .map(|dep| dep.name.to_owned())
                .collect::<Vec<String>>()
                .join(&*separator);
            let states = pending
                .iter()
                .map(|dep| last_state(langs, dep.name, &dep.state))
                .collect::<Vec<String>>()
                .join(&separator);
            let logs = traced(first.name, engine.logs_tail(first.name, LOG_LINES).await);
            return Err(HealthError::Timeout(with_log_tail(
                timeout_head(
                    langs,
                    wait,
                    crate::l10n::text(
                        langs,
                        "plugin-settings-health-container",
                        &[("container", waiting.into())],
                    ),
                    names,
                    waited(wait.started),
                    states,
                ),
                probe_block(&first.probes, langs),
                &logs,
                langs,
            )));
        }
        sleep(POLL).await;
    }
    Ok(())
}

/// 还没满足的依赖和它最近一次看到的状态、探针结果（超时报告用）。
struct Pending<'a> {
    name: &'a str,
    condition: DependCondition,
    state: String,
    probes: Vec<Probe>,
}
