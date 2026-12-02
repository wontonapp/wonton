use wonton_protocol::media::{MediaFailureCode, TaskState};

use super::super::TaskService;
use super::common::{assert_illegal, cached_store, clock, failure, fixture, hook, seeded, stored};

#[test]
fn a_concurrent_cancel_wins_over_a_failure_in_flight() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);
    // fail 读到任务、还没落库时，别处把它取消
    hook(move || {
        let store = cached_store();
        let mut task = store.task_any(id).unwrap();
        let expected = task.state.clone();
        let expected_retry_count = task.retry_count;
        task.state = TaskState::Cancelled;
        assert!(
            store
                .save_task(&task, &expected, expected_retry_count)
                .unwrap()
        );
    });

    assert_illegal(
        service.fail(id, failure(MediaFailureCode::TransportUnavailable)),
        TaskState::Cancelled,
        TaskState::WaitingNetwork,
    );
    let task = stored(&store, 1);
    assert_eq!(task.state, TaskState::Cancelled);
    assert_eq!(task.retry_count, 0, "失败那次没落库，计数不加");
}

#[test]
fn two_failures_in_flight_keep_both_counts() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);
    // 第一次 fail 还没落库时，另一次失败先落
    hook(move || {
        let other = TaskService::with_clock(cached_store(), clock);
        other
            .fail(id, failure(MediaFailureCode::TransportUnavailable))
            .unwrap();
    });

    let seen = service
        .fail(id, failure(MediaFailureCode::TransportUnavailable))
        .unwrap();
    assert_eq!(seen.retry_after_secs, Some(2), "重读后按下一次退避算");
    assert_eq!(stored(&store, 1).retry_count, 2);
}

#[test]
fn two_failures_while_both_wait_do_not_share_a_count() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);
    service
        .fail(id, failure(MediaFailureCode::TransportUnavailable))
        .unwrap();

    // 两边都读到 `WaitingNetwork` 和同一个计数，另一边的先落
    hook(move || {
        let other = TaskService::with_clock(cached_store(), clock);
        let seen = other
            .fail(id, failure(MediaFailureCode::TransportUnavailable))
            .unwrap();
        assert_eq!(seen.retry_after_secs, Some(2));
    });

    let seen = service
        .fail(id, failure(MediaFailureCode::TransportUnavailable))
        .unwrap();
    assert_eq!(seen.retry_after_secs, Some(4), "重读后按第三次算");
    let task = stored(&store, 1);
    assert_eq!(task.retry_count, 3, "两次失败都要记");
    assert_eq!(
        task.next_attempt_at,
        Some(clock() + 4),
        "后一次到点不被顶掉"
    );
}
