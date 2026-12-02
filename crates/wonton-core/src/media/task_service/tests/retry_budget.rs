use wonton_protocol::media::{MediaFailureCode, TaskState};

use super::common::{clock, failure, fixture, seeded, stored};

#[test]
fn local_io_retries_once_and_plugin_failures_three_times() {
    let (_dir, store, service) = fixture();
    let io = seeded(&store, 1);
    let seen = service
        .fail(io, failure(MediaFailureCode::LocalIo))
        .unwrap();
    assert_eq!(seen.retry_after_secs, Some(1));
    assert_eq!(stored(&store, 1).state, TaskState::WaitingNetwork);
    service
        .fail(io, failure(MediaFailureCode::LocalIo))
        .unwrap();
    assert!(matches!(stored(&store, 1).state, TaskState::Failed(_)));

    let plugin = seeded(&store, 2);
    for secs in [1u32, 2, 4] {
        let seen = service
            .fail(plugin, failure(MediaFailureCode::PluginUnavailable))
            .unwrap();
        assert_eq!(seen.retry_after_secs, Some(secs));
    }
    service
        .fail(plugin, failure(MediaFailureCode::PluginUnavailable))
        .unwrap();
    assert!(matches!(stored(&store, 2).state, TaskState::Failed(_)));
}

#[test]
fn rate_limited_waits_its_own_time_and_does_not_count() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);
    let mut limited = failure(MediaFailureCode::RateLimited);
    limited.retry_after_secs = Some(7);

    for _ in 0..8 {
        let seen = service.fail(id, limited.clone()).unwrap();
        assert_eq!(seen.retry_after_secs, Some(7));
        let task = stored(&store, 1);
        assert_eq!(task.state, TaskState::WaitingNetwork);
        assert_eq!(task.retry_count, 0);
    }

    let seen = service
        .fail(id, failure(MediaFailureCode::RateLimited))
        .unwrap();
    assert_eq!(seen.retry_after_secs, Some(1), "没给时间就按 1 秒");

    let mut zero = failure(MediaFailureCode::RateLimited);
    zero.retry_after_secs = Some(0);
    let seen = service.fail(id, zero).unwrap();
    assert_eq!(seen.retry_after_secs, Some(1), "上游给 0 秒也至少歇 1 秒");
    assert_eq!(stored(&store, 1).next_attempt_at, Some(clock() + 1));
    assert!(service.due(clock()).unwrap().is_empty(), "不在当场到点");
}
