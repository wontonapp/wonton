//! 停止：只记第一次的原因，位置只增不减，各停止原因落到各自的终态。

use super::*;

#[test]
fn stopping_twice_keeps_the_first_reason_and_the_latest_position() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    service.stop(session.id, 5_000, StopReason::User).unwrap();

    let again = service.stop(session.id, 8_000, StopReason::Error).unwrap();
    assert_eq!(again.stop_reason, Some(StopReason::User));
    assert_eq!(again.state, TaskStateAlias::Cancelled);
    assert_eq!(stored(&store, session.id).session.position_ms, 8_000);
}

#[test]
fn a_smaller_stop_position_keeps_the_older_one() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    service.stop(session.id, 5_000, StopReason::User).unwrap();

    let again = service.stop(session.id, 3_000, StopReason::Error).unwrap();
    assert_eq!(again.position_ms, 5_000);
    assert_eq!(again.stop_reason, Some(StopReason::User));
    assert_eq!(stored(&store, session.id).session.position_ms, 5_000);
}

#[test]
fn stop_reasons_map_to_each_terminal_state() {
    let (_dir, _store, service) = fixture();
    let (finished, _) = play(&service, ALICE, PHONE, 0);
    service.control(finished.id, ControlOp::Pause).unwrap();
    let done = service
        .stop(finished.id, 500, StopReason::Finished)
        .unwrap();
    assert_eq!(done.state, TaskStateAlias::Done);
    assert_eq!(done.stop_reason, Some(StopReason::Finished));

    let (failed, _) = play(&service, BOB, PHONE, 0);
    let failed = service.stop(failed.id, 500, StopReason::Error).unwrap();
    assert!(matches!(failed.state, TaskStateAlias::Failed(_)));
    assert_eq!(failed.stop_reason, Some(StopReason::Error));

    let (agent, _) = play(&service, CAROL, PHONE, 0);
    let cancelled = service.stop(agent.id, 500, StopReason::Agent).unwrap();
    assert_eq!(cancelled.state, TaskStateAlias::Cancelled);
    assert_eq!(cancelled.stop_reason, Some(StopReason::Agent));
}

#[test]
fn an_error_stop_from_waiting_network_walks_through_running_to_failed() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    let mut waiting = stored(&store, session.id);
    waiting.session.state = TaskStateAlias::WaitingNetwork;
    assert!(
        store
            .save_session_cas(&waiting.session, waiting.version)
            .unwrap()
    );

    let stopped = service.stop(session.id, 1_000, StopReason::Error).unwrap();
    assert!(matches!(stopped.state, TaskStateAlias::Failed(_)));
    assert_eq!(stopped.stop_reason, Some(StopReason::Error));
}

#[test]
fn an_unknown_state_stops_straight_to_the_terminal_state() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    let mut odd = stored(&store, session.id);
    odd.session.state = TaskStateAlias::Other("melting".into());
    assert!(store.save_session_cas(&odd.session, odd.version).unwrap());

    let stopped = service.stop(session.id, 1_000, StopReason::User).unwrap();
    assert_eq!(stopped.state, TaskStateAlias::Cancelled);
    assert_eq!(stopped.stop_reason, Some(StopReason::User));
    assert_eq!(
        stored(&store, session.id).session.state,
        TaskStateAlias::Cancelled
    );
}

#[test]
fn a_smaller_stop_on_a_terminal_session_without_a_reason_keeps_the_position() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    let mut terminal = stored(&store, session.id);
    terminal.session.state = TaskStateAlias::Cancelled;
    terminal.session.position_ms = 5_000;
    assert!(
        store
            .save_session_cas(&terminal.session, terminal.version)
            .unwrap()
    );

    let stopped = service.stop(session.id, 3_000, StopReason::User).unwrap();
    assert_eq!(stopped.position_ms, 5_000);
    assert_eq!(stopped.stop_reason, Some(StopReason::User));
    assert_eq!(stored(&store, session.id).session.position_ms, 5_000);
}

#[test]
fn an_unknown_stop_reason_cancels_and_keeps_its_raw_value() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    let stopped = service
        .stop(session.id, 500, StopReason::Other("sleep".into()))
        .unwrap();
    assert_eq!(stopped.state, TaskStateAlias::Cancelled);
    assert_eq!(stopped.stop_reason, Some(StopReason::Other("sleep".into())));
    // 库里按原值存，读回来仍是原值，不落成 `Error`。
    assert_eq!(
        stored(&store, session.id).session.stop_reason,
        Some(StopReason::Other("sleep".into()))
    );
}
