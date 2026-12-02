use wonton_protocol::media::{MediaFailureCode, MediaTask, PauseReason, TaskId, TaskState};

use super::super::TaskServiceError;
use super::common::{assert_illegal, failure, fixture, seeded, stored, task};

#[test]
fn pause_resume_and_cancel_follow_the_machine() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);

    service.pause(id, PauseReason::User).unwrap();
    assert_eq!(
        stored(&store, 1).state,
        TaskState::Paused(PauseReason::User)
    );
    service.pause(id, PauseReason::Agent).unwrap();
    assert_eq!(
        stored(&store, 1).state,
        TaskState::Paused(PauseReason::Agent)
    );
    service.resume(id).unwrap();
    assert_eq!(stored(&store, 1).state, TaskState::Queued);
    service.cancel(id).unwrap();
    assert_eq!(stored(&store, 1).state, TaskState::Cancelled);

    assert_illegal(service.resume(id), TaskState::Cancelled, TaskState::Queued);
    assert_illegal(
        service.cancel(id),
        TaskState::Cancelled,
        TaskState::Cancelled,
    );

    let mut queued = task(2);
    queued.state = TaskState::Queued;
    store.create_task(&queued).unwrap();
    // 排队中的“继续”什么也不用做；排队中也能暂停（设备还没开始取字节的下载）。
    service.resume(queued.id).unwrap();
    assert_eq!(stored(&store, 2).state, TaskState::Queued);
    service.pause(queued.id, PauseReason::User).unwrap();
    assert_eq!(
        stored(&store, 2).state,
        TaskState::Paused(PauseReason::User)
    );
    service.cancel(queued.id).unwrap();
    assert_eq!(stored(&store, 2).state, TaskState::Cancelled);

    let waiting = seeded(&store, 3);
    service
        .fail(waiting, failure(MediaFailureCode::TransportUnavailable))
        .unwrap();
    service.resume(waiting).unwrap();
    assert_eq!(stored(&store, 3).state, TaskState::Queued);
    assert_eq!(stored(&store, 3).next_attempt_at, None);
}

#[test]
fn waiting_power_resumes_to_queued_and_clears_the_time() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);
    let written = store
        .save_task(
            &MediaTask {
                state: TaskState::WaitingPower,
                ..stored(&store, 1)
            },
            &TaskState::Running,
            0,
        )
        .unwrap();
    assert!(written);

    service.resume(id).unwrap();
    let task = stored(&store, 1);
    assert_eq!(task.state, TaskState::Queued);
    assert_eq!(task.next_attempt_at, None);
}

#[test]
fn a_missing_task_is_not_found() {
    let (_dir, _store, service) = fixture();
    assert!(matches!(
        service.cancel(TaskId::from_u128(99)),
        Err(TaskServiceError::Store(
            crate::media::store::MediaStoreError::TaskNotFound { .. }
        ))
    ));
}
