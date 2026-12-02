//! 同一人换设备起播时接管：旧会话被停成接管，位置和终态都保留，别的人不受影响。

use super::*;

#[test]
fn a_second_device_takes_over_and_keeps_the_last_position() {
    let (_dir, store, service) = fixture();
    let (old, none) = play(&service, ALICE, PHONE, 42_000);
    assert_eq!(none, None);

    let (new, taken) = play(&service, ALICE, TABLET, 0);
    assert_eq!(taken, Some(old.id));
    assert_ne!(new.id, old.id);

    let stopped = stored(&store, old.id);
    assert_eq!(stopped.session.stop_reason, Some(StopReason::TakenOver));
    assert_eq!(stopped.session.state, TaskStateAlias::Cancelled);
    assert_eq!(stopped.session.position_ms, 42_000);
    assert_eq!(
        service.active(ALICE).unwrap().map(|session| session.id),
        Some(new.id)
    );
    assert_illegal(
        service.control(old.id, ControlOp::Pause),
        TaskStateAlias::Cancelled,
        TaskStateAlias::Paused(wonton_protocol::media::PauseReason::User),
    );
}

#[test]
fn two_people_do_not_take_each_other_over() {
    let (_dir, _store, service) = fixture();
    let (alice, taken) = play(&service, ALICE, PHONE, 0);
    assert_eq!(taken, None);
    let (bob, taken) = play(&service, BOB, PHONE, 0);
    assert_eq!(taken, None);

    assert_eq!(service.active(ALICE).unwrap().map(|s| s.id), Some(alice.id));
    assert_eq!(service.active(BOB).unwrap().map(|s| s.id), Some(bob.id));
}

#[test]
fn an_old_device_stop_after_takeover_only_moves_the_position() {
    let (_dir, store, service) = fixture();
    let (old, _) = play(&service, ALICE, PHONE, 10_000);
    play(&service, ALICE, TABLET, 0);

    let stopped = service.stop(old.id, 12_000, StopReason::User).unwrap();
    assert_eq!(stopped.stop_reason, Some(StopReason::TakenOver));
    assert_eq!(stopped.position_ms, 12_000);
    assert_eq!(
        stored(&store, old.id).session.state,
        TaskStateAlias::Cancelled
    );
}
