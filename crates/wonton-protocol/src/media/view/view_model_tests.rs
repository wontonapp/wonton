//! 契约测试：任务视图和播放页视图的往返。

use serde::Serialize;
use uuid::Uuid;

use super::super::super::session::QueueMode;
use super::super::super::task::{Progress, ProgressUnit, TaskState};
use super::super::super::tests::item;
use super::super::action::DoneItem;
use super::*;

fn roundtrip<T>(value: &T) -> T
where
    T: Serialize + serde::de::DeserializeOwned,
{
    let json = serde_json::to_value(value).unwrap();
    serde_json::from_value(json).unwrap()
}

#[test]
fn media_view_model_roundtrips() {
    let view = MediaViewModel {
        tasks: vec![TaskView {
            id: Uuid::nil(),
            kind: TaskKind::Download,
            title: "海边".into(),
            state: TaskState::Running,
            progress: Progress {
                done: 10,
                total: Some(100),
                unit: ProgressUnit::Bytes,
            },
            failure: None,
            items: vec![
                ItemView {
                    item_id: "i1".into(),
                    name: "a.jpg".into(),
                    state: ItemState::Running,
                    upload_offset: 10,
                },
                ItemView {
                    item_id: "i2".into(),
                    name: "b.jpg".into(),
                    state: ItemState::Queued,
                    upload_offset: 0,
                },
            ],
            items_cursor: Some("next".into()),
        }],
        quota: Some(QuotaView {
            provider_upload: QuotaEntry {
                used: 1_000,
                limit: Some(10_000),
            },
            device_offline: QuotaEntry {
                used: 0,
                limit: None,
            },
        }),
        failure: None,
    };
    assert_eq!(roundtrip(&view), view);
    assert_eq!(
        serde_json::to_value(DoneItem {
            item: item(),
            local_path: Some("/data/x".into()),
        })
        .unwrap()["local_path"],
        "/data/x"
    );
}

#[test]
fn playback_view_model_roundtrips_without_a_plan() {
    let view = PlaybackViewModel {
        session: PlaybackSession {
            id: Uuid::nil(),
            person: "Alice".into(),
            device: "phone".into(),
            item: item(),
            state: TaskState::Preparing,
            position_ms: 0,
            plan: None,
            stop_reason: None,
        },
        queue: Some(Queue {
            revision: 0,
            entries: vec![item()],
            cursor: None,
            mode: QueueMode::Sequential,
            sleep_at_ms: None,
        }),
        plan: None,
        failure: None,
    };
    assert_eq!(roundtrip(&view), view);
}
