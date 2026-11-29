//! 每个带 `Other` 的枚举遇到不认识的取值都落 `Other`，整份状态不因此解析失败。

use super::*;

#[test]
fn unknown_kinds_are_other() {
    parses_as_other::<EntryKind>(json!({"kind": "future"}));
    parses_as_other::<ClientAuthKind>(json!("future"));
    parses_as_other::<EntryBlock>(json!("future"));
    parses_as_other::<PublicRuleMode>(json!("future"));
    parses_as_other::<PendingOp>(json!("future"));
    parses_as_other::<CertificateState>(json!({"state": "future"}));
    parses_as_other::<CaaState>(json!("future"));
    parses_as_other::<LanRecordState>(json!({"state": "future"}));
    parses_as_other::<IngressKind>(json!("future"));
    parses_as_other::<GateState>(json!({"state": "future"}));
    parses_as_other::<PublicReach>(json!("future"));
    parses_as_other::<ProbeResult>(json!("future"));
    parses_as_other::<PendingChangeKind>(json!("future"));
    parses_as_other::<ClientsFailure>(json!("future"));
    parses_as_other::<ClientsState>(json!({"state": "future"}));
}
