use wonton_protocol::media::{MediaFailureCode, PauseReason};

use super::common::{advance, clock, failure, fixture, seeded};

#[test]
fn due_only_lists_waiting_network_tasks_that_are_due() {
    let (_dir, store, service) = fixture();
    let due = seeded(&store, 1);
    service
        .fail(due, failure(MediaFailureCode::TransportUnavailable))
        .unwrap();
    advance(1);
    let later = seeded(&store, 2);
    service
        .fail(later, failure(MediaFailureCode::TransportUnavailable))
        .unwrap();
    let paused = seeded(&store, 3);
    service.pause(paused, PauseReason::User).unwrap();

    // 到点的只有 due；第二条还没到点，暂停的不算
    assert_eq!(service.due(clock()).unwrap().len(), 1);
    advance(1);
    let listed: Vec<_> = service
        .due(clock())
        .unwrap()
        .into_iter()
        .map(|task| task.id)
        .collect();
    assert_eq!(listed, vec![due, later]);
}
