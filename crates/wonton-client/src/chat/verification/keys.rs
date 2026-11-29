//! 取回私钥和备份：期限、按间隔再要缺的秘密，以及到齐或到期时收尾。

use tokio::time::Instant;
use wonton_matrix::MatrixSession;
use wonton_protocol::{VerificationCancel, VerificationStage};

use super::super::ChatLink;
use super::super::handoff;
use super::super::recovery;
use super::super::view;
use super::state::{FIRST_ASK, Flow, KEYS_TIMEOUT, LATE_ASK, LATE_ASK_MAX};

pub(super) async fn key_deadline(deadline: Option<Instant>, ready: bool) {
    if ready {
        return;
    }
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

/// 排下一次再要缺的秘密的时间：期限之内按开始取钥匙后 `FIRST_ASK` × (2ⁿ⁺¹ − 1) 的间隔翻倍。
pub(super) fn schedule_ask(flow: &mut Flow) {
    let Some(deadline) = flow.keys_deadline else {
        return;
    };
    let started = deadline - KEYS_TIMEOUT;
    let at = started + FIRST_ASK * ((2u32 << flow.asked.min(16)) - 1);
    flow.next_ask = (at < deadline).then_some(at);
}

pub(super) async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// 缺的秘密再要一次。要不成只记日志，照常到期以 `KeysMissing` 结束。
///
/// 以 `KeysMissing` 结束后接着按 [`LATE_ASK`] 翻倍再要：对方在把本机记成“已验证”之前收到的请求会直接丢掉
/// （matrix-sdk 0.19.1），丢了又没人再要，秘密就永远到不齐，页面上一直停在“没取全”。
pub(super) async fn ask_again(session: &MatrixSession, flow: &mut Option<Flow>) {
    let Some(flow) = flow.as_mut() else { return };
    flow.next_ask = None;
    let late = flow.late;
    if late {
        let wait = LATE_ASK
            .saturating_mul(1 << flow.late_asked.min(4))
            .min(LATE_ASK_MAX);
        flow.late_asked += 1;
        flow.next_ask = Some(Instant::now() + wait);
    } else {
        flow.asked += 1;
        schedule_ask(flow);
    }
    let asked = if late { flow.late_asked } else { flow.asked };
    match session.request_missing_secrets().await {
        Ok(requested) => {
            tracing::info!(
                asked,
                late,
                requested,
                "asked other devices again for missing secrets"
            )
        }
        Err(error) => {
            tracing::warn!(%error, "could not ask other devices again for missing secrets")
        }
    }
}

pub(in crate::chat) fn keys_ready(session: &MatrixSession) -> bool {
    let state = session.encryption_state();
    state.verification == wonton_matrix::Verification::Verified
        && state.recovery == wonton_matrix::Recovery::Enabled
}

/// 取钥匙的期限到了就以 `KeysMissing` 结束，之后秘密才到齐就改成完成。
///
/// 以 `KeysMissing` 结束后 `keys_deadline` 已经清掉，迟到的秘密靠 `late` 继续认：清掉以后的加密状态变化仍要
/// 走到这里，不然迟到的秘密到齐了也停在“没取全”。
pub(super) fn finish_keys(
    link: &ChatLink,
    session: &MatrixSession,
    flow: &mut Option<Flow>,
    expired: bool,
) {
    let Some(waiting) = flow.as_ref() else { return };
    if waiting.keys_deadline.is_none() && !waiting.late {
        return;
    }
    let state = session.encryption_state();
    let complete = keys_ready(session);
    if !complete && !expired {
        return;
    }
    link.view.send_modify(|view| {
        // 读取 SDK 的同一份状态，Done 不会先于快照上的 Verified + Enabled。
        view.encryption.verification = view::verification(state.verification);
        view.encryption.recovery = view::recovery(state.recovery);
        if complete {
            view.encryption.can_verify_with_other_device = false;
        }
        recovery::refresh(&mut view.encryption);
        if let Some(snapshot) = view.encryption.verification_flow.as_mut() {
            snapshot.stage = if complete {
                VerificationStage::Done
            } else {
                VerificationStage::Cancelled {
                    reason: VerificationCancel::KeysMissing,
                }
            };
        }
    });
    if let Some(flow) = flow.as_mut() {
        flow.finished = true;
        flow.keys_deadline = None;
        flow.late = !complete;
        flow.next_ask = (!complete).then(|| Instant::now() + LATE_ASK);
    }
    if !complete {
        handoff::verification_ended(link);
    }
}
