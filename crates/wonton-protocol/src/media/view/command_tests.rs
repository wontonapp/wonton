//! 契约测试：命令往返。

use serde::Serialize;
use uuid::Uuid;

use super::*;

fn roundtrip<T>(value: &T) -> T
where
    T: Serialize + serde::de::DeserializeOwned,
{
    let json = serde_json::to_value(value).unwrap();
    serde_json::from_value(json).unwrap()
}

#[test]
fn device_command_roundtrips() {
    let command = DeviceCommand {
        command_id: Uuid::nil(),
        seq: 7,
        body: MediaAction::Playback {
            session: Uuid::nil(),
        },
    };
    assert_eq!(roundtrip(&command), command);
}
