//! 契约测试：控制动作和停播原因的形状、未知取值落 `Other`。

use serde::Serialize;

use super::*;

fn roundtrip<T>(value: &T) -> T
where
    T: Serialize + serde::de::DeserializeOwned,
{
    let json = serde_json::to_value(value).unwrap();
    serde_json::from_value(json).unwrap()
}

#[test]
fn unknown_control_ops_and_stop_reasons_fall_to_other() {
    let ctl: ControlOp = serde_json::from_value(serde_json::json!({"speed": 2})).unwrap();
    assert_eq!(ctl, ControlOp::Other("speed".into()));
    assert_eq!(
        serde_json::to_value(&ctl).unwrap(),
        serde_json::json!("speed")
    );

    let ctl: ControlOp = serde_json::from_value(serde_json::json!("rewind")).unwrap();
    assert_eq!(ctl, ControlOp::Other("rewind".into()));

    let reason: StopReason = serde_json::from_value(serde_json::json!("sleep")).unwrap();
    assert_eq!(reason, StopReason::Other("sleep".into()));
}

#[test]
fn control_ops_use_their_shapes() {
    let json = serde_json::to_value(ControlOp::Volume(80)).unwrap();
    assert_eq!(json, serde_json::json!({"volume": 80}));
    let json = serde_json::to_value(ControlOp::SetAudio(2)).unwrap();
    assert_eq!(json, serde_json::json!({"set_audio": 2}));
    let json = serde_json::to_value(ControlOp::SetSubtitle(Some(3))).unwrap();
    assert_eq!(json, serde_json::json!({"set_subtitle": 3}));
    assert_eq!(roundtrip(&ControlOp::Play), ControlOp::Play);
}

#[test]
fn stop_reasons_are_snake_case() {
    assert_eq!(
        serde_json::to_value(StopReason::TakenOver).unwrap(),
        serde_json::json!("taken_over")
    );
}
