use wonton_protocol::media::{MediaFailureCode, PauseReason, TaskState};

use super::common::{failure, fixture, seeded, stored};

#[test]
fn suspended_by_system_pauses_without_counting() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);
    let seen = service
        .fail(id, failure(MediaFailureCode::SuspendedBySystem))
        .unwrap();
    assert_eq!(seen.retry_after_secs, None);
    let task = stored(&store, 1);
    assert_eq!(
        task.state,
        TaskState::Paused(PauseReason::SuspendedBySystem)
    );
    assert_eq!(task.retry_count, 0);
    assert_eq!(task.next_attempt_at, None);

    service.resume(id).unwrap();
    assert_eq!(stored(&store, 1).state, TaskState::Queued);
}
