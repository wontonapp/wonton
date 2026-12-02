//! 会话不存在：控制、停止、上报都带着会话号报回。

use super::*;

#[test]
fn a_missing_session_reports_its_id() {
    let (_dir, _store, service) = fixture();
    let ghost = PlaybackSessionIdAlias::from_u128(99);
    assert!(matches!(
        service.control(ghost, ControlOp::Pause),
        Err(SessionServiceError::Store(MediaStoreError::SessionNotFound { session, .. }))
            if session == ghost
    ));
    assert!(matches!(
        service.stop(ghost, 0, StopReason::User),
        Err(SessionServiceError::Store(
            MediaStoreError::SessionNotFound { .. }
        ))
    ));
    assert!(matches!(
        service.progress(ghost, 0, 1_000_000),
        Err(SessionServiceError::Store(
            MediaStoreError::SessionNotFound { .. }
        ))
    ));
}
