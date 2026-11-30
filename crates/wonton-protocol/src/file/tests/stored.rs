//! 手机落盘时的写法。

use super::*;

/// 契约：这些写进手机上的 `transfers.json`。改了写法，旧文件就读不懂，整个列表会被挪到 `.bad`。
#[test]
fn what_is_stored_on_the_phone_keeps_its_spelling() {
    let failed = |kind: &str| json!({"type": kind, "reason": "storage_full", "message": "满了"});
    let reason = || (FileFailure::StorageFull, "满了".to_owned());
    for (state, stored) in [
        (TransferState::Running, json!({"type": "running"})),
        (TransferState::Paused, json!({"type": "paused"})),
        (TransferState::Done, json!({"type": "done"})),
        (
            TransferState::LinkNotSent {
                reason: reason().0,
                message: reason().1,
            },
            failed("link_not_sent"),
        ),
        (
            TransferState::Failed {
                reason: reason().0,
                message: reason().1,
            },
            failed("failed"),
        ),
    ] {
        assert_eq!(serde_json::to_value(&state).unwrap(), stored);
        assert_eq!(
            serde_json::from_value::<TransferState>(stored).unwrap(),
            state
        );
    }
    for (source, stored) in [
        (
            UploadSource::Path { path: "/a".into() },
            json!({"type": "path", "path": "/a"}),
        ),
        (
            UploadSource::Opaque {
                handle: "content://a".into(),
            },
            json!({"type": "opaque", "handle": "content://a"}),
        ),
    ] {
        assert_eq!(serde_json::to_value(&source).unwrap(), stored);
        assert_eq!(
            serde_json::from_value::<UploadSource>(stored).unwrap(),
            source
        );
    }
}
