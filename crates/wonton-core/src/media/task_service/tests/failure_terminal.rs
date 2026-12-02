use wonton_protocol::media::{MediaFailureCode, TaskState};

use super::common::{assert_illegal, failure, fixture, seeded, stored};

#[test]
fn failing_a_terminal_task_is_illegal_and_keeps_it() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);
    service.cancel(id).unwrap();

    assert_illegal(
        service.fail(id, failure(MediaFailureCode::TransportUnavailable)),
        TaskState::Cancelled,
        TaskState::WaitingNetwork,
    );
    assert_eq!(stored(&store, 1).state, TaskState::Cancelled);
}
