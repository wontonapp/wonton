//! 主人在本页做的操作：开始、接受、确认、判为不同、取消，以及交接中的自动接受。

use std::sync::Arc;

use wonton_matrix::{Error, MatrixSession};
use wonton_protocol::{VerificationCancel, VerificationStage};

use super::super::ChatLink;
use super::super::handoff;
use super::super::lock;
use super::incoming::install;
use super::session::{active, current_session};
use super::snapshot::{fail, failed_attempt, update};
use super::state::{Command, Flow, Operation};

pub(super) async fn apply_command(
    link: &ChatLink,
    session: &Arc<MatrixSession>,
    flow: &mut Option<Flow>,
    command: Command,
) {
    match command {
        Command::Start(attempt) => {
            if let Some(old) = flow.take()
                && old.verification.flow().is_ok_and(|old| active(&old.stage))
                && let Err(error) = old.verification.cancel().await
            {
                tracing::info!(%error, "could not cancel the unanswered request before asking again");
            }
            let result = session.request_self_verification().await;
            if !current_session(link, session) {
                return;
            }
            // 发布结果和放开 `starting` 在同一把锁里（同 `receive`）：壳一看到失败就重试时，
            // `start_verification` 不会撞上还没放开的 `starting`、报“没准备好”。
            let mut control = lock(&link.verification);
            match result {
                Ok(request) => install(link, flow, request),
                Err(error) => failed_attempt(link, attempt, &error),
            }
            if let Some(control) = control.as_mut() {
                control.starting = false;
            }
        }
        Command::Skip => {
            if let Some(old) = flow.take()
                && !old.finished
                && let Err(error) = old.verification.cancel().await
            {
                tracing::info!(%error, "could not cancel the verification when skipping the key handoff");
            }
            if current_session(link, session) {
                handoff::forget(link);
            }
        }
        Command::Operate(flow_id, operation) => {
            let fetching = flow
                .as_ref()
                .is_some_and(|flow| flow.keys_deadline.is_some());
            if fetching && matches!(operation, Operation::Cancel) {
                let mut control = lock(&link.verification);
                link.view.send_modify(|view| {
                    if let Some(snapshot) = view.encryption.verification_flow.as_mut() {
                        snapshot.stage = VerificationStage::Cancelled {
                            reason: VerificationCancel::ByMe,
                        };
                    }
                    super::super::recovery::refresh(&mut view.encryption);
                });
                if let Some(flow) = flow.as_mut() {
                    flow.finished = true;
                    flow.keys_deadline = None;
                    flow.late = false;
                    flow.next_ask = None;
                }
                if let Some(control) = control.as_mut() {
                    control.operating = false;
                }
                return;
            }
            if let Some(verification) = flow.as_ref().map(|flow| flow.verification.clone()) {
                let result = match verification.flow() {
                    Ok(snapshot) if snapshot.flow_id == flow_id => match operation {
                        Operation::Accept => verification.accept().await,
                        Operation::Confirm => verification.confirm().await,
                        Operation::Mismatch => verification.mismatch().await,
                        Operation::Cancel => verification.cancel().await,
                    },
                    Ok(_) => Err(Error::InvalidInput(
                        "Verification flow ID does not match".into(),
                    )),
                    Err(error) => Err(error),
                };
                if !current_session(link, session) {
                    return;
                }
                let mut control = lock(&link.verification);
                match result {
                    Ok(()) => match verification.flow() {
                        Ok(snapshot) => update(link, flow, snapshot),
                        Err(error) => fail(link, flow, &error),
                    },
                    Err(error) => fail(link, flow, &error),
                }
                if let Some(control) = control.as_mut() {
                    control.operating = false;
                }
                return;
            }
            if let Some(control) = lock(&link.verification).as_mut() {
                control.operating = false;
            }
        }
    }
}

/// 自动接受（ADR-0087）：和主人点“接受”走同一条路，确认仍由主人在两边点“相同”。
pub(super) async fn accept(
    link: &ChatLink,
    session: &Arc<MatrixSession>,
    flow: &mut Option<Flow>,
    flow_id: String,
) {
    if let Some(control) = lock(&link.verification).as_mut() {
        control.operating = true;
    }
    let command = Command::Operate(flow_id, Operation::Accept);
    apply_command(link, session, flow, command).await;
}
