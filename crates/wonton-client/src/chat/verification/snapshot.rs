//! 把 SDK 的快照和失败写进聊天视图：去重、清过期流程、把原因归成问题文本。

use tokio::time::Instant;
use wonton_matrix::Error;
use wonton_protocol::{ChatProblem, VerificationCancel, VerificationFlow, VerificationStage};

use super::super::ChatLink;
use super::super::handoff;
use super::super::recovery;
use super::super::view;
use super::session::active;
use super::state::{FIRST_ASK, Flow, KEYS_TIMEOUT};

pub(super) fn update(link: &ChatLink, flow: &mut Option<Flow>, snapshot: VerificationFlow) {
    let stage = &snapshot.stage;
    if let Some(flow) = flow.as_mut() {
        if flow.keys_deadline.is_some()
            && active(stage)
            && *stage != VerificationStage::FetchingKeys
        {
            return;
        }
        if *stage == VerificationStage::FetchingKeys && flow.keys_deadline.is_none() {
            // 又进到“正在取回密钥”：新的期限从这一刻算，没过期限的再要间隔也从头来。
            flow.keys_deadline = Some(Instant::now() + KEYS_TIMEOUT);
            flow.asked = 0;
            flow.next_ask = Some(Instant::now() + FIRST_ASK);
            flow.late = false;
            flow.late_asked = 0;
        }
    }
    let terminal = !active(stage);
    let finished = flow.as_ref().is_some_and(|f| f.finished);
    // 第一次走到终态（完成以外）：旧设备那一页不能一直停在“交出密钥”，要重新出码。
    let ended = terminal && *stage != VerificationStage::Done && !finished;
    // 页重新打开时清掉了旧结果：后到的同一条终态快照不再把它放回去。
    if terminal && finished && link.view.borrow().encryption.verification_flow.is_none() {
        return;
    }
    set_snapshot(link, snapshot);
    if terminal && let Some(flow) = flow.as_mut() {
        flow.finished = true;
        flow.keys_deadline = None;
        flow.late = false;
        flow.next_ask = None;
    }
    if ended {
        handoff::verification_ended(link);
    }
}

pub(super) fn fail(link: &ChatLink, flow: &mut Option<Flow>, error: &Error) {
    link.view.send_modify(|view| {
        if let Some(snapshot) = view.encryption.verification_flow.as_mut() {
            snapshot.stage = VerificationStage::Cancelled {
                reason: VerificationCancel::Failed,
            };
        }
        recovery::refresh(&mut view.encryption);
    });
    if let Some(flow) = flow.as_mut() {
        flow.finished = true;
        flow.keys_deadline = None;
        flow.late = false;
        flow.next_ask = None;
    }
    handoff::verification_ended(link);
    report(link, error);
}

/// 发不出确认请求：留一个以失败结束的快照，壳照常给“重新开始”，原因进 `problem`。
pub(in crate::chat) fn failed_attempt(link: &ChatLink, attempt: String, error: &Error) {
    set_snapshot(
        link,
        VerificationFlow {
            flow_id: attempt,
            started_here: true,
            other_device_id: String::new(),
            other_device_name: None,
            stage: VerificationStage::Cancelled {
                reason: VerificationCancel::Failed,
            },
        },
    );
    report(link, error);
}

pub(super) fn report(link: &ChatLink, error: &Error) {
    tracing::info!(%error, "Device verification failed");
    link.view.send_modify(|view| {
        view.problem = Some(ChatProblem {
            reason: view::failure(error),
            message: error.to_string(),
        })
    });
}

fn set_snapshot(link: &ChatLink, snapshot: VerificationFlow) {
    link.view.send_if_modified(|view| {
        if view.encryption.verification_flow.as_ref() == Some(&snapshot) {
            return false;
        }
        view.encryption.verification_flow = Some(snapshot);
        recovery::refresh(&mut view.encryption);
        true
    });
}
