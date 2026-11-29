//! 失败类别带着自己的 HTTP 状态和线上名字，`Other` 不带状态。

use super::*;

#[test]
fn failures_keep_their_status_and_wire_name() {
    for (failure, status) in [
        (ClientsFailure::Unauthenticated, Some(401)),
        (ClientsFailure::PluginUnavailable, Some(503)),
        (ClientsFailure::CredentialsFailed, Some(502)),
        (ClientsFailure::InvalidInput, Some(400)),
        (ClientsFailure::Conflict, Some(409)),
        (ClientsFailure::LanUnavailable, Some(422)),
        (ClientsFailure::PortQuotaExceeded, Some(409)),
        (ClientsFailure::NotRegistered, Some(409)),
        (ClientsFailure::SetupPending, Some(409)),
        (ClientsFailure::CoreNotInContainer, Some(422)),
        (ClientsFailure::EntryClosed, Some(409)),
        (ClientsFailure::IngressUnavailable, Some(503)),
        (ClientsFailure::PublicAccessOff, Some(409)),
        (ClientsFailure::Other, None),
    ] {
        assert_eq!(failure.http_status(), status, "{failure:?}");
        assert_eq!(
            serde_json::to_value(failure).unwrap(),
            json!(failure.as_str()),
            "{failure:?}"
        );
    }
    round_trip(
        json!({"error": {"kind": "conflict", "message": "先发一次密码"}}),
        ClientsErrorBody {
            error: ClientsProblem {
                kind: ClientsFailure::Conflict,
                message: "先发一次密码".into(),
            },
        },
    );
}
