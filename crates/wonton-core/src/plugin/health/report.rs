//! 失败与文本：把等待、失败原因、探针和日志尾巴拼成给 App 看的整句。

use tokio::time::Instant;

use super::super::docker::Engine;
use super::super::health_gate::Wait;
use super::super::languages::Languages;
use super::classify::{Failure, HealthError};
use super::probe::Probe;
use crate::l10n;

/// 失败时带上容器最后这么多行日志：只留几十行时，慢启动的应用真正的原因（第一行 FATAL）已经被截掉了。
/// 字节上限在 [`Engine::logs_tail`]。
pub(super) const LOG_LINES: usize = 200;

/// 等了多久，取整秒（不足一秒报 0）。
pub(super) fn waited(started: Instant) -> String {
    Instant::now().duration_since(started).as_secs().to_string()
}

/// 最后看到的状态带上是谁的：单个目标只有等待的那个容器，多依赖时每个依赖各一条。
pub(super) fn last_state(langs: &Languages, container: &str, state: &str) -> String {
    crate::l10n::text(
        langs,
        "plugin-settings-health-state",
        &[("container", container.into()), ("state", state.into())],
    )
}

/// 超时的第一段：谁在等、等谁、时限、已经等了多久、每个待就绪依赖最后看到的状态，再一句下一步。
pub(super) fn timeout_head(
    langs: &Languages,
    wait: Wait,
    waiting: String,
    pending: String,
    waited: String,
    states: String,
) -> String {
    format!(
        "{}\n{}",
        crate::l10n::text(
            langs,
            "plugin-settings-health-timeout",
            &[
                ("waiting", waiting.into()),
                ("pending", pending.into()),
                ("waited", waited.into()),
                ("budget", wait.budget.as_secs().to_string().into()),
                ("states", states.into()),
            ],
        ),
        crate::l10n::text(langs, "plugin-settings-health-timeout-next", &[]),
    )
}

/// 失败变成报错：附上容器最近的日志，让人不用去查 Docker 就能看出原因。
pub(super) async fn failure_error(
    engine: &Engine,
    container: &str,
    failure: Failure,
    langs: &Languages,
) -> HealthError {
    match failure {
        Failure::Exited(code) => {
            let logs = traced(container, engine.logs_tail(container, LOG_LINES).await);
            HealthError::Exited(with_log_tail(
                crate::l10n::text(
                    langs,
                    "plugin-settings-health-exited",
                    &[("container", container.into()), ("code", code.into())],
                ),
                String::new(),
                &logs,
                langs,
            ))
        }
        Failure::Other(e) => e,
    }
}

/// 日志同时进核心日志：安装失败后容器会被回滚删掉，只看得到错误的人不至于连日志都没了。
pub(super) fn traced(container: &str, logs: String) -> String {
    if !logs.is_empty() {
        tracing::warn!(%container, logs = %logs, "容器失败时的日志");
    }
    logs
}

/// 错误正文加上日志尾巴一段：没有探针就不留空行，和以前的排版一致。
pub(super) fn with_log_tail(head: String, probes: String, logs: &str, langs: &Languages) -> String {
    let tail = crate::l10n::text(langs, "plugin-settings-health-log-tail", &[]);
    if probes.is_empty() {
        format!("{head}\n{tail}\n{logs}")
    } else {
        format!("{head}\n{probes}{tail}\n{logs}")
    }
}

/// 健康检查失败的原因：带上最后一条探针的退出码和输出，让人不用去查 Docker 就能看出原因。
pub(super) fn unhealthy_reason(container: &str, probe: Option<Probe>, langs: &Languages) -> String {
    let name = ("container", container.into());
    match probe {
        Some(Probe {
            exit_code: Some(code),
            output,
        }) => l10n::text(
            langs,
            "plugin-install-container-unhealthy",
            &[
                name,
                ("code", code.to_string().into()),
                ("output", output.into()),
            ],
        ),
        Some(Probe {
            exit_code: None,
            output,
        }) => l10n::text(
            langs,
            "plugin-install-container-unhealthy-nocode",
            &[name, ("output", output.into())],
        ),
        None => l10n::text(langs, "plugin-install-container-unhealthy-noprobe", &[name]),
    }
}

/// 探针结果排成一段，和日志尾巴并列。没有 `Health.Log` 的旧 Docker 返回空段，错误和以前一样。
pub(super) fn probe_block(probes: &[Probe], langs: &Languages) -> String {
    if probes.is_empty() {
        return String::new();
    }
    let mut block = format!(
        "{}\n",
        crate::l10n::text(langs, "plugin-settings-health-probes", &[])
    );
    for probe in probes {
        // Docker 的探针输出常以换行结尾：trim_end 再拼，每条一行。
        let output = probe.output.trim_end();
        let line = match probe.exit_code {
            Some(code) => crate::l10n::text(
                langs,
                "plugin-settings-health-probe-line",
                &[("code", code.into()), ("output", output.into())],
            ),
            None => crate::l10n::text(
                langs,
                "plugin-settings-health-probe-line-unknown",
                &[("output", output.into())],
            ),
        };
        block.push_str(&line);
        block.push('\n');
    }
    block
}
