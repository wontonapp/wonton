use wonton_protocol::media::{MediaFailureCode, PauseReason, TaskState};

use super::common::{advance, clock, failure, fixture, seeded, stored};

#[test]
fn network_failures_back_off_then_die() {
    let (_dir, store, service) = fixture();
    let id = seeded(&store, 1);

    for secs in [1u32, 2, 4, 8, 16, 32, 60] {
        let seen = service
            .fail(id, failure(MediaFailureCode::TransportUnavailable))
            .unwrap();
        assert_eq!(seen.retry_after_secs, Some(secs));
        let task = stored(&store, 1);
        assert_eq!(task.state, TaskState::WaitingNetwork);
        assert_eq!(task.next_attempt_at, Some(clock() + u64::from(secs)));
        assert!(service.due(clock()).unwrap().is_empty(), "还没到点");
        advance(u64::from(secs));
        assert_eq!(service.due(clock()).unwrap().len(), 1, "{secs} 秒后该到点");
    }

    let seen = service
        .fail(id, failure(MediaFailureCode::TransportUnavailable))
        .unwrap();
    assert_eq!(seen.retry_after_secs, None);
    let task = stored(&store, 1);
    assert_eq!(task.retry_count, 7);
    assert_eq!(
        task.state,
        TaskState::Failed(failure(MediaFailureCode::TransportUnavailable))
    );
    assert_eq!(task.next_attempt_at, None);
}

#[test]
fn every_failure_code_takes_its_backoff() {
    let (_dir, store, service) = fixture();

    // 能退的：先退满自己的次数，再失败
    let delayed = [
        (MediaFailureCode::LocalIo, 1u32),
        (MediaFailureCode::PluginUnavailable, 3),
        (MediaFailureCode::TransportUnavailable, 7),
        (MediaFailureCode::Protocol, 7),
        (MediaFailureCode::UpstreamError, 7),
    ];
    for (n, (code, times)) in delayed.into_iter().enumerate() {
        let id = seeded(&store, n as u128);
        for _ in 0..times {
            let seen = service.fail(id, failure(code.clone())).unwrap();
            assert!(seen.retry_after_secs.is_some(), "{code:?}");
            assert_eq!(stored(&store, n as u128).state, TaskState::WaitingNetwork);
        }
        service.fail(id, failure(code.clone())).unwrap();
        assert!(
            matches!(stored(&store, n as u128).state, TaskState::Failed(_)),
            "{code:?} 用完次数该失败"
        );
    }

    // 按上游时间退，不限次数
    let limited = seeded(&store, 20);
    for _ in 0..9 {
        service
            .fail(limited, failure(MediaFailureCode::RateLimited))
            .unwrap();
    }
    assert_eq!(stored(&store, 20).state, TaskState::WaitingNetwork);
    assert_eq!(stored(&store, 20).retry_count, 0);

    // 系统挂了不算失败
    let suspended = seeded(&store, 21);
    let seen = service
        .fail(suspended, failure(MediaFailureCode::SuspendedBySystem))
        .unwrap();
    assert_eq!(seen.retry_after_secs, None);
    assert_eq!(
        stored(&store, 21).state,
        TaskState::Paused(PauseReason::SuspendedBySystem)
    );

    // 八类加上认不得的码直接失败
    let once = [
        MediaFailureCode::LocalSourceUnavailable,
        MediaFailureCode::LocalPermissionDenied,
        MediaFailureCode::LocalStorageFull,
        MediaFailureCode::AuthenticationRequired,
        MediaFailureCode::PermissionDenied,
        MediaFailureCode::UnsupportedByDevice,
        MediaFailureCode::MediaGone,
        MediaFailureCode::ServerStorageFull,
        MediaFailureCode::Other("quantum".into()),
    ];
    for (n, code) in once.into_iter().enumerate() {
        let id = seeded(&store, 30 + n as u128);
        let seen = service.fail(id, failure(code.clone())).unwrap();
        assert_eq!(seen.retry_after_secs, None, "{code:?}");
        let task = stored(&store, 30 + n as u128);
        assert_eq!(task.state, TaskState::Failed(failure(code.clone())));
        assert_eq!(task.retry_count, 0, "{code:?} 不占重试次数");
        assert_eq!(task.next_attempt_at, None);
    }
}
