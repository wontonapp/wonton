//! 位置：上报按五秒节流，暂停和 seek 跳过节流，起始位置超过时长就夹到时长。

use super::*;

#[test]
fn progress_is_throttled_to_one_per_five_seconds() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);

    assert!(service.progress(session.id, 1_000, 1_000_000).unwrap());
    advance(500);
    assert!(!service.progress(session.id, 2_000, 1_000_500).unwrap());
    advance(500);
    assert!(!service.progress(session.id, 3_000, 1_001_000).unwrap());
    assert_eq!(stored(&store, session.id).session.position_ms, 1_000);

    advance(4_000);
    assert!(service.progress(session.id, 4_000, 1_005_000).unwrap());
    assert_eq!(stored(&store, session.id).session.position_ms, 4_000);
    advance(4_999);
    assert!(!service.progress(session.id, 5_000, 1_009_999).unwrap());
    assert_eq!(stored(&store, session.id).session.position_ms, 4_000);
}

#[test]
fn pause_seek_and_stop_skip_the_throttle() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    assert!(service.progress(session.id, 1_000, 1_000_000).unwrap());

    advance(100);
    let paused = service.control(session.id, ControlOp::Pause).unwrap();
    assert_eq!(
        paused.state,
        TaskStateAlias::Paused(wonton_protocol::media::PauseReason::User)
    );
    // pause 把节流基准推到现在，紧接着的上报仍然落不了。
    assert!(!service.progress(session.id, 2_000, 1_000_100).unwrap());

    let sought = service
        .control(session.id, ControlOp::SeekMs(9_000))
        .unwrap();
    assert_eq!(sought.position_ms, 9_000);
    assert!(!service.progress(session.id, 3_000, 1_000_200).unwrap());

    let stopped = service.stop(session.id, 12_000, StopReason::User).unwrap();
    assert_eq!(stopped.position_ms, 12_000);
    assert_eq!(stopped.state, TaskStateAlias::Cancelled);
    assert_eq!(stopped.stop_reason, Some(StopReason::User));
    assert_eq!(stored(&store, session.id).session.position_ms, 12_000);
}

#[test]
fn progress_after_stop_does_not_land() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    service.stop(session.id, 5_000, StopReason::User).unwrap();

    advance(60_000);
    assert!(!service.progress(session.id, 9_000, clock()).unwrap());
    assert_eq!(stored(&store, session.id).session.position_ms, 5_000);
}

#[test]
fn a_start_position_beyond_the_duration_is_clamped() {
    let (_dir, _store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 999_999);
    assert_eq!(session.position_ms, 180_000);
}
