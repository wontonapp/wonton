//! 探测请求：读容器状态、跑核心的网页探针，取回探针结果并清掉终端控制字符。

use bollard::models::{ContainerStateStatusEnum, HealthStatusEnum};
use tokio::time::Instant;

use super::super::compose::DependCondition;
use super::super::docker::{Engine, EngineError};
use super::super::languages::Languages;
use super::classify::{Failure, Observation, Snapshot, Target, verdict};
use crate::http::HttpClient;

/// 失败时带上最近几次探针的结果：Docker 至多存 5 条，3 次足够看出趋势。
const PROBES_KEPT: usize = 3;
/// 每条探针输出截到 1 KiB，防止刷屏。
const PROBE_OUTPUT_LIMIT: usize = 1024;

/// 核心直连网页服务的探针；默认网页路径只在容器没有健康检查时使用。
pub struct WebuiHealth {
    pub endpoint: super::super::upstreams::Endpoint,
    pub path: String,
    pub fallback: bool,
}

/// 一次健康检查探针：退出码和输出在 Docker 的 `State.Health.Log[]` 里，是失败原因的出处。
pub(super) struct Probe {
    pub(super) exit_code: Option<i64>,
    pub(super) output: String,
}

/// 最近 `keep` 条探针，最旧的在前。没有 `Health.Log` 的旧 Docker 为空。
pub(super) fn recent_probes(state: &bollard::models::ContainerState, keep: usize) -> Vec<Probe> {
    let Some(log) = state.health.as_ref().and_then(|h| h.log.as_ref()) else {
        return Vec::new();
    };
    log.iter()
        .rev()
        .take(keep)
        .rev()
        .map(|entry| Probe {
            exit_code: entry.exit_code,
            output: clean_output(entry.output.as_deref().unwrap_or_default()),
        })
        .collect()
}

/// 探针输出常带终端控制字符：先去掉完整的 CSI 转义序列（`\x1b[参数 中间字节 结尾字节`，如
/// `\x1b[31m`），只滤 ESC 会留下 `[31m` 这样的残渣；再滤掉其余控制字符（保留换行和制表），按字符
/// 边界截到 1 KiB。日志尾巴没有脱敏，这里同样只截断、不新写脱敏规则。
fn clean_output(raw: &str) -> String {
    let cleaned: String = strip_csi(raw)
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    let mut end = cleaned.len().min(PROBE_OUTPUT_LIMIT);
    while !cleaned.is_char_boundary(end) {
        end -= 1;
    }
    cleaned[..end].to_owned()
}

/// 去掉 CSI 序列：ESC 后跟 `[`，参数字节（0x30–0x3F）和中间字节（0x20–0x2F），0x40–0x7E 结束。
/// 输出被截断在序列中间时同样整段去掉。
fn strip_csi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            while chars
                .peek()
                .is_some_and(|b| ('\u{20}'..='\u{3f}').contains(b))
            {
                chars.next();
            }
            if chars
                .peek()
                .is_some_and(|b| ('\u{40}'..='\u{7e}').contains(b))
            {
                chars.next();
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub(super) async fn observe(
    engine: &Engine,
    http: &HttpClient,
    container: &str,
    target: Target,
    webui_health: Option<&WebuiHealth>,
    running_since: &mut Option<Instant>,
    langs: &Languages,
) -> Result<Observation, Failure> {
    let info = engine
        .inspect_container(container)
        .await
        .map_err(|e| Failure::Other(e.into()))?
        .ok_or_else(|| {
            Failure::Other(
                EngineError::NotFound(crate::l10n::text(
                    langs,
                    "plugin-settings-health-container-missing",
                    &[("container", container.into())],
                ))
                .into(),
            )
        })?;
    let state = info.state.unwrap_or_default();
    let status = state.status.unwrap_or(ContainerStateStatusEnum::EMPTY);
    let probes = recent_probes(&state, PROBES_KEPT);
    let health = state.health.and_then(|h| h.status);
    let has_check = matches!(
        health,
        Some(HealthStatusEnum::STARTING | HealthStatusEnum::HEALTHY | HealthStatusEnum::UNHEALTHY)
    );
    let exit_code = state.exit_code.unwrap_or_default();
    let label = format!(
        "{status:?}{}",
        health.map(|h| format!(" / {h:?}")).unwrap_or_default()
    );
    // 只有在跑的网页容器才值得探测：别的状态由下面的判定先行处理。
    let webui = match webui_health {
        Some(webui)
            if matches!(
                target,
                Target::Ready | Target::Depend(DependCondition::ServiceHealthy)
            ) && status == ContainerStateStatusEnum::RUNNING
                && webui.applies(has_check) =>
        {
            let outcome = super::super::upstreams::status(
                http,
                &webui.endpoint,
                &webui.path,
                super::super::upstreams::PROBE_TIMEOUT,
            )
            .await;
            Some((format!("GET {}", webui.path), outcome))
        }
        _ => None,
    };

    verdict(
        Snapshot {
            status,
            health,
            has_check,
            exit_code,
            label,
            probes,
            webui,
        },
        container,
        target,
        running_since,
        langs,
    )
}
