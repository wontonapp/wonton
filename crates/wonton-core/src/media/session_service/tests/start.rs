//! 同时起播：两人各起一条，同一人只留下一条活动会话。

use super::*;

#[test]
fn concurrent_starts_leave_exactly_one_active() {
    let (_dir, store, service) = fixture();
    let service = Arc::new(service);
    let barrier = Arc::new(Barrier::new(2));
    let threads: Vec<_> = [PHONE, TABLET]
        .into_iter()
        .map(|device| {
            let service = Arc::clone(&service);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                service.start(&request(ALICE, device, 10), plan())
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap().unwrap();
    }

    let sessions = store.sessions(Some(ALICE)).unwrap();
    assert_eq!(sessions.len(), 2);
    let active = store.active_session(ALICE).unwrap().unwrap();
    let stopped: Vec<_> = sessions
        .iter()
        .filter(|session| session.id != active.session.id)
        .collect();
    assert_eq!(stopped.len(), 1);
    assert_eq!(stopped[0].stop_reason, Some(StopReason::TakenOver));
    assert!(stopped[0].state.is_terminal());
    assert_eq!(
        service.active(ALICE).unwrap().unwrap().id,
        active.session.id
    );
}
