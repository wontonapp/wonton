use wonton_protocol::media::{ItemState, MediaFailure, MediaFailureCode, TaskState, TaskTarget};

use super::common::{assert_illegal, failure, fixture, seeded, stored, task};

#[test]
fn authentication_required_can_be_retried_as_a_new_task() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);
    service
        .fail(id, failure(MediaFailureCode::AuthenticationRequired))
        .unwrap();

    let new = service.retry(id).unwrap();
    assert_ne!(new.id, id);
    assert_eq!(new.retry_of, Some(id));
    assert_eq!(new.retry_count, 0);
    assert_eq!(new.state, TaskState::Queued);
    assert_eq!(new.next_attempt_at, None);
    assert_eq!(new.progress.done, 0);
    let TaskTarget::Upload(items) = &new.target else {
        panic!("上传任务的目标应该是上传");
    };
    assert_eq!(items[0].state, ItemState::Queued);
    assert_eq!(items[0].upload_offset, 0);
    assert!(matches!(
        stored(&store, 1).state,
        TaskState::Failed(MediaFailure {
            code: MediaFailureCode::AuthenticationRequired,
            ..
        })
    ));
    assert_eq!(stored(&store, new.id.as_u128()).state, TaskState::Queued);
}

#[test]
fn every_terminal_state_can_be_retried_but_running_cannot() {
    let (_dir, store, service) = fixture();
    let terminals = [
        TaskState::Done,
        TaskState::Partial,
        TaskState::Failed(failure(MediaFailureCode::MediaGone)),
        TaskState::Cancelled,
    ];
    for (n, state) in terminals.into_iter().enumerate() {
        let mut task = task(n as u128);
        task.state = state.clone();
        store.create_task(&task).unwrap();
        let new = service.retry(task.id).unwrap();
        assert_eq!(new.retry_of, Some(task.id), "{state:?}");
    }

    let running = seeded(&store, 10);
    assert_illegal(
        service.retry(running),
        TaskState::Running,
        TaskState::Queued,
    );
}
