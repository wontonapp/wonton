//! 核心启动后的核对和网页等待：只看一眼或反复探测，不走完整的依赖等待。

use std::time::Duration;

use bollard::models::{ContainerStateStatusEnum, HealthStatusEnum};
use tokio::time::{Instant, sleep};

use super::super::docker::{Engine, EngineError};
use super::super::health_gate::Wait;
use super::super::languages::Languages;
use super::super::oom::{OomLimit, oom_reason};
use super::classify::{Checked, HealthError};
use super::probe::recent_probes;
use super::report::{timeout_head, unhealthy_reason, waited};
use super::scheduler::POLL;
use crate::http::HttpClient;
use crate::l10n;

/// 核心重启后核对容器：一次性服务“已退出、退出码 0”是正常状态，长期运行的服务要在运行、健康检查不能失败。
pub async fn check_now(
    engine: &Engine,
    container: &str,
    service: &str,
    one_shot: bool,
    langs: &Languages,
) -> Result<Checked, EngineError> {
    let Some(info) = engine.inspect_container(container).await? else {
        return Ok(Checked::Missing(l10n::text(
            langs,
            "plugin-install-container-missing",
            &[("name", container.into())],
        )));
    };
    let state = info.state.unwrap_or_default();
    let status = state.status.unwrap_or(ContainerStateStatusEnum::EMPTY);
    let exit_code = state.exit_code.unwrap_or_default();
    let last_probe = recent_probes(&state, 1).pop();
    let health = state.health.and_then(|h| h.status);
    let running = status == ContainerStateStatusEnum::RUNNING;
    let limit = OomLimit::of(info.host_config.as_ref());
    // 只杀了子进程时主进程可以自己以 0 退出，`OOMKilled` 也是 true：一次性服务这样算做完了。
    if state.oom_killed == Some(true) && !running && !(one_shot && exit_code == 0) {
        return Ok(Checked::Failed(oom_reason(service, limit, langs)));
    }
    Ok(match (one_shot, status) {
        (true, ContainerStateStatusEnum::EXITED) if exit_code == 0 => Checked::Completed,
        (true, _) if running => Checked::Completed,
        (true, _) => Checked::Failed(crate::l10n::text(
            langs,
            "plugin-install-one-shot-failed",
            &[
                ("container", container.into()),
                ("status", format!("{status:?}").into()),
                ("code", exit_code.to_string().into()),
            ],
        )),
        (false, ContainerStateStatusEnum::EXITED | ContainerStateStatusEnum::CREATED) => {
            Checked::Stopped
        }
        (false, _) if !running => Checked::Failed(crate::l10n::text(
            langs,
            "plugin-install-container-not-running",
            &[
                ("container", container.into()),
                ("status", format!("{status:?}").into()),
            ],
        )),
        (false, _) => match health {
            Some(HealthStatusEnum::HEALTHY) => Checked::Healthy,
            Some(HealthStatusEnum::STARTING) => Checked::Starting,
            Some(HealthStatusEnum::UNHEALTHY) => {
                Checked::Failed(unhealthy_reason(container, last_probe, langs))
            }
            _ => Checked::Running,
        },
    })
}

/// 反复请求网页入口，直到返回非 5xx 的响应。
pub async fn wait_webui(
    client: &HttpClient,
    endpoint: &super::super::upstreams::Endpoint,
    path: &str,
    container: &str,
    wait: Wait,
    langs: &Languages,
) -> Result<(), HealthError> {
    let url = endpoint.url(path);
    loop {
        let last_error =
            match super::super::upstreams::status(client, endpoint, path, Duration::from_secs(5))
                .await
            {
                Ok(status) if status < 500 => return Ok(()),
                Ok(status) => format!("HTTP {status}"),
                Err(e) => e.to_string(),
            };
        if Instant::now() >= wait.at {
            let state = crate::l10n::text(
                langs,
                "plugin-settings-health-webui-state",
                &[
                    ("method", format!("GET {path}").into()),
                    ("error", last_error.clone().into()),
                ],
            );
            return Err(HealthError::Timeout(timeout_head(
                langs,
                wait,
                crate::l10n::text(
                    langs,
                    "plugin-settings-health-container",
                    &[("container", container.into())],
                ),
                url,
                waited(wait.started),
                state,
            )));
        }
        sleep(POLL).await;
    }
}
