use wonton_protocol::JoinOutcome;
use wonton_tunnel::pair::{PairResponse, RejectReason};

pub(super) fn rejected(reason: RejectReason, message: &str) -> PairResponse {
    PairResponse::Rejected {
        reason,
        message: message.to_owned(),
    }
}

pub(super) fn joining(outcome: JoinOutcome) -> PairResponse {
    PairResponse::Joining {
        outcome,
        role: None,
        invited_by: None,
    }
}
