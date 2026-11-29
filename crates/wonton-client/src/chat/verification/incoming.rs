//! 对方发来的验证请求：同一条流程就更新，新的才建起来。

use tokio::time::Instant;
use wonton_matrix::SelfVerification;
use wonton_protocol::VerificationStage;

use super::super::ChatLink;
use super::super::handoff;
use super::super::lock;
use super::session::active;
use super::snapshot::{fail, report, update};
use super::state::Flow;

pub(super) fn receive(link: &ChatLink, flow: &mut Option<Flow>, request: SelfVerification) {
    let _control = lock(&link.verification);
    let snapshot = match request.flow() {
        Ok(snapshot) => snapshot,
        Err(error) => {
            report(link, &error);
            return;
        }
    };
    if let Some(current) = flow.as_ref() {
        let previous = match current.verification.flow() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                fail(link, flow, &error);
                return;
            }
        };
        let same_flow = previous.flow_id == snapshot.flow_id;
        if same_flow {
            if current.finished && snapshot.stage == VerificationStage::FetchingKeys {
                return;
            }
            update(link, flow, snapshot);
            return;
        }
        if !current.finished {
            update(link, flow, previous);
        }
        if !active(&snapshot.stage) {
            return;
        }
    }
    install(link, flow, request);
}

pub(super) fn install(link: &ChatLink, flow: &mut Option<Flow>, verification: SelfVerification) {
    let changes = Box::pin(verification.changes());
    match verification.flow() {
        Ok(snapshot) => {
            let waiting = snapshot.started_here
                && snapshot.stage == VerificationStage::Requested
                && handoff::receiving(&link.view.borrow().encryption) == Some(true);
            *flow = Some(Flow {
                verification,
                changes,
                keys_deadline: None,
                asked: 0,
                next_ask: None,
                late: false,
                late_asked: 0,
                finished: false,
                answer_by: waiting.then(|| Instant::now() + handoff::ANSWER_WAIT),
            });
            update(link, flow, snapshot);
        }
        Err(error) => report(link, &error),
    }
}
