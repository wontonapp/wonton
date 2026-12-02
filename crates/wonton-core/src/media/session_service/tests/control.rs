//! 控制操作：音轨与字幕的选中翻转、seek 夹到时长、不认识的操作用原值报回。

use super::*;

#[test]
fn track_controls_flip_the_plan_selection() {
    let (_dir, _store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);

    let picked = service.control(session.id, ControlOp::SetAudio(1)).unwrap();
    let plan = picked.plan.unwrap();
    assert_eq!(
        plan.audio.iter().map(|t| t.selected).collect::<Vec<_>>(),
        vec![false, true]
    );

    let picked = service
        .control(session.id, ControlOp::SetSubtitle(Some(1)))
        .unwrap();
    let plan = picked.plan.unwrap();
    assert_eq!(
        plan.subtitles
            .iter()
            .map(|t| t.selected)
            .collect::<Vec<_>>(),
        vec![false, true]
    );

    let picked = service
        .control(session.id, ControlOp::SetSubtitle(None))
        .unwrap();
    assert!(picked.plan.unwrap().subtitles.iter().all(|t| !t.selected));
}

#[test]
fn seek_is_clamped_to_the_duration() {
    let (_dir, _store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    let sought = service
        .control(session.id, ControlOp::SeekMs(999_999))
        .unwrap();
    assert_eq!(sought.position_ms, 180_000);
}

#[test]
fn an_unknown_control_op_is_refused_with_its_raw_name() {
    let (_dir, store, service) = fixture();
    let (session, _) = play(&service, ALICE, PHONE, 0);
    let error = service
        .control(session.id, ControlOp::Other("speed".into()))
        .unwrap_err();
    assert!(
        matches!(&error, SessionServiceError::UnsupportedControl(raw) if raw == "speed"),
        "{error}"
    );
    assert_eq!(stored(&store, session.id).session.position_ms, 0);
}
