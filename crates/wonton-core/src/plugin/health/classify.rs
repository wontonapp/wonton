//! 读到的容器状态怎么归类：够不够目标、不够为什么失败，以及对外的核对结果和错误类别。

use std::time::Duration;

use bollard::models::{ContainerStateStatusEnum, HealthStatusEnum};
use tokio::time::Instant;

use super::super::compose::DependCondition;
use super::super::docker::EngineError;
use super::super::languages::Languages;
use super::probe::Probe;
use crate::http::HttpError;

/// 没有健康检查的容器至少要稳定运行这么久才算就绪，避免把“启动即崩溃”当成成功。
const STABLE_FOR: Duration = Duration::from_secs(3);

#[derive(Debug, thiserror::Error)]
pub enum HealthError {
    #[error(transparent)]
    Engine(#[from] EngineError),
    /// 等到时限还在等：给 App 看的整句，构造点按当次语言写好（ADR-0043）。
    #[error("{0}")]
    Timeout(String),
    #[error("{0}")]
    Unhealthy(String),
    #[error("{0}")]
    Exited(String),
    #[error("{0}")]
    NoHealthcheck(String),
}

/// 等待目标状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// compose `depends_on` 的条件。
    Depend(DependCondition),
    /// 安装完成前的最终检查：有健康检查就等到 healthy，否则要求稳定运行。
    Ready,
}

/// 容器达到目标时的情形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    /// 健康检查通过。
    Healthy,
    /// 没有用到健康检查：稳定运行了一段时间、已经启动或以 0 退出。
    Running,
}

pub(super) enum Observation {
    Done(Readiness),
    /// 还没到目标：状态描述和最近几次探针的结果（超时报告用）。
    Waiting {
        state: String,
        probes: Vec<Probe>,
        /// 这一轮探测了网页入口（超时报告据此决定等的是 URL 还是容器状态）。
        probed: bool,
    },
}

pub(super) enum Failure {
    Exited(i64),
    Other(HealthError),
}

/// 容器这一次读到的快照，够不够 `target` 由 [`verdict`] 判。
pub(super) struct Snapshot {
    pub(super) status: ContainerStateStatusEnum,
    pub(super) health: Option<HealthStatusEnum>,
    pub(super) has_check: bool,
    pub(super) exit_code: i64,
    pub(super) label: String,
    pub(super) probes: Vec<Probe>,
    /// 核心 HTTP 探针的请求（`GET <路径>`）和结果，没有探测时为空。
    pub(super) webui: Option<(String, Result<u16, HttpError>)>,
}

/// 读到的状态够不够 `target`：不够就继续等，够不了就给出失败原因。
pub(super) fn verdict(
    snapshot: Snapshot,
    container: &str,
    target: Target,
    running_since: &mut Option<Instant>,
    langs: &Languages,
) -> Result<Observation, Failure> {
    let Snapshot {
        status,
        health,
        has_check,
        exit_code,
        label,
        probes,
        webui,
    } = snapshot;
    let probed = webui.is_some();
    if target == Target::Depend(DependCondition::ServiceCompletedSuccessfully) {
        return match status {
            ContainerStateStatusEnum::EXITED if exit_code == 0 => {
                Ok(Observation::Done(Readiness::Running))
            }
            ContainerStateStatusEnum::EXITED | ContainerStateStatusEnum::DEAD => {
                Err(Failure::Exited(exit_code))
            }
            _ => Ok(Observation::Waiting {
                state: label,
                probes,
                probed,
            }),
        };
    }
    if matches!(
        status,
        ContainerStateStatusEnum::EXITED | ContainerStateStatusEnum::DEAD
    ) {
        return Err(Failure::Exited(exit_code));
    }
    let running = status == ContainerStateStatusEnum::RUNNING;
    // 只要“起来了”的依赖，健康检查再差也够：商店里的 `service_started` 用在转发器这类容器上，
    // 它们后面那个服务健不健康是另一条依赖的事。
    if target == Target::Depend(DependCondition::ServiceStarted) && running {
        return Ok(Observation::Done(Readiness::Running));
    }
    // 判成不健康不等于没救：慢主机上的数据库冷启动会先探针全失败再恢复，继续等到期限，
    // 不能一看到 unhealthy 就回滚（盲测 immich-db-start-timeout）。
    if health == Some(HealthStatusEnum::UNHEALTHY) {
        return Ok(Observation::Waiting {
            state: label,
            probes,
            probed,
        });
    }
    if let Some((request, outcome)) = webui {
        return match outcome {
            Ok(200..=499) => Ok(Observation::Done(Readiness::Healthy)),
            Ok(code) => Ok(Observation::Waiting {
                state: format!("{label} / {request} → HTTP {code}"),
                probes,
                probed,
            }),
            Err(e) => Ok(Observation::Waiting {
                state: format!("{label} / {request} → {e}"),
                probes,
                probed,
            }),
        };
    }
    match target {
        Target::Depend(DependCondition::ServiceHealthy) if !has_check => Err(Failure::Other(
            HealthError::NoHealthcheck(crate::l10n::text(
                langs,
                "plugin-settings-health-no-healthcheck",
                &[("container", container.into())],
            )),
        )),
        Target::Depend(DependCondition::ServiceHealthy) | Target::Ready if has_check => {
            if health == Some(HealthStatusEnum::HEALTHY) {
                Ok(Observation::Done(Readiness::Healthy))
            } else {
                Ok(Observation::Waiting {
                    state: label,
                    probes,
                    probed,
                })
            }
        }
        Target::Ready if running => {
            let since = *running_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= STABLE_FOR {
                Ok(Observation::Done(Readiness::Running))
            } else {
                Ok(Observation::Waiting {
                    state: label,
                    probes,
                    probed,
                })
            }
        }
        _ => {
            *running_since = None;
            Ok(Observation::Waiting {
                state: label,
                probes,
                probed,
            })
        }
    }
}

/// 核心启动时核对一个容器的结果：只看一眼，不等待。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// 一次性服务已经以 0 退出（或者被重新运行着）。
    Completed,
    /// 长期运行，健康检查通过。
    Healthy,
    /// 容器有健康检查，但还在启动；核心的默认网页探测不能抢先把它算健康。
    Starting,
    /// 长期运行，但没有健康检查：只知道它在运行。
    Running,
    /// 常驻容器已退出或已创建但未启动。
    Stopped,
    /// 容器不在：Docker 数据丢了、被手动删了，或者还没建出来。原因如实给出。
    Missing(String),
    /// 不在应有的状态，原因如实给出。
    Failed(String),
}
