//! 队列上的上一首、下一首：顺序走到头就留在原地，只有整队循环才绕回开头。

use super::*;

#[test]
fn next_and_prev_walk_the_queue() {
    let (_dir, store, service) = fixture();
    let queue = Queue {
        revision: 1,
        entries: vec![item("a"), item("b"), item("c")],
        cursor: Some(0),
        mode: QueueMode::Sequential,
        sleep_at_ms: None,
    };
    store.save_queue(ALICE, &queue).unwrap();
    let (session, _) = play(&service, ALICE, PHONE, 30_000);

    let next = service.control(session.id, ControlOp::Next).unwrap();
    assert_eq!(next.item.id, "b");
    assert_eq!(next.position_ms, 0);
    assert!(next.plan.is_none());
    assert_eq!(store.queue(ALICE).unwrap().unwrap().cursor, Some(1));

    let prev = service.control(session.id, ControlOp::Prev).unwrap();
    assert_eq!(prev.item.id, "a");
    assert_eq!(store.queue(ALICE).unwrap().unwrap().cursor, Some(0));

    service.control(session.id, ControlOp::Prev).unwrap();
    assert_eq!(
        stored(&store, session.id).session.item.id,
        "a",
        "到头的再往前留在第一条"
    );
}

#[test]
fn next_wraps_at_the_end_only_in_repeat_all() {
    let (_dir, store, service) = fixture();
    let mut queue = Queue {
        revision: 1,
        entries: vec![item("a"), item("b")],
        cursor: Some(1),
        mode: QueueMode::RepeatAll,
        sleep_at_ms: None,
    };
    store.save_queue(ALICE, &queue).unwrap();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    let next = service.control(session.id, ControlOp::Next).unwrap();
    assert_eq!(next.item.id, "a");

    queue.mode = QueueMode::Sequential;
    queue.cursor = Some(1);
    store.save_queue(ALICE, &queue).unwrap();
    let stayed = service.control(session.id, ControlOp::Next).unwrap();
    assert_eq!(stayed.item.id, "a");
    assert_eq!(stored(&store, session.id).session.item.id, "a");
}
