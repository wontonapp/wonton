use std::cell::{Cell, RefCell};
use std::sync::Arc;

use tempfile::TempDir;
use wonton_protocol::media::{
    IllegalTransition, ItemState, MediaFailure, MediaFailureCode, MediaTask, Progress,
    ProgressUnit, TaskId, TaskKind, TaskState, TaskTarget, UploadItem,
};

use super::super::{TaskService, TaskServiceError};
use crate::media::store::Store;

const PERSON: &str = "@alice:one.example.test";

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(1_700_000_000) };
    static HOOK: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    static CACHED: RefCell<Option<Arc<Store>>> = const { RefCell::new(None) };
}

/// 读钟；挂了钩子就在这一次先插一手，用来造两次锁之间的并发。
pub fn clock() -> u64 {
    if let Some(hook) = HOOK.with(|hook| hook.borrow_mut().take()) {
        hook();
    }
    NOW.with(Cell::get)
}

pub fn hook(hook: impl FnOnce() + 'static) {
    HOOK.with(|slot| *slot.borrow_mut() = Some(Box::new(hook)));
}

/// 在钩子里拿库，模拟别处并发写。
pub fn cached_store() -> Arc<Store> {
    CACHED.with(|store| store.borrow().clone().unwrap())
}

pub fn advance(secs: u64) {
    NOW.with(|now| now.set(now.get() + secs));
}

pub fn fixture() -> (TempDir, Arc<Store>, TaskService) {
    NOW.with(|now| now.set(1_700_000_000));
    HOOK.with(|slot| *slot.borrow_mut() = None);
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    CACHED.with(|cached| *cached.borrow_mut() = Some(Arc::clone(&store)));
    let service = TaskService::with_clock(Arc::clone(&store), clock);
    (dir, store, service)
}

pub fn task(id: u128) -> MediaTask {
    MediaTask {
        id: TaskId::from_u128(id),
        kind: TaskKind::Upload,
        person: PERSON.into(),
        device: "phone".into(),
        target: TaskTarget::Upload(vec![UploadItem {
            item_id: "one".into(),
            path: "/photos/one.jpg".into(),
            size: 10,
            checksum: None,
            taken_at: None,
            state: ItemState::Done,
            upload_offset: 10,
        }]),
        state: TaskState::Running,
        progress: Progress {
            done: 0,
            total: Some(10),
            unit: ProgressUnit::Bytes,
        },
        retry_count: 0,
        retry_of: None,
        next_attempt_at: None,
        created_at: 1_700_000_000_000,
        partial_failures: Vec::new(),
    }
}

pub fn seeded(store: &Store, id: u128) -> TaskId {
    let task = task(id);
    store.create_task(&task).unwrap();
    task.id
}

pub fn stored(store: &Store, id: u128) -> MediaTask {
    store.task(PERSON, TaskId::from_u128(id)).unwrap().unwrap()
}

pub fn failure(code: MediaFailureCode) -> MediaFailure {
    MediaFailure {
        code,
        message: "炸了".into(),
        retry_after_secs: None,
    }
}

pub fn assert_illegal<T>(result: Result<T, TaskServiceError>, from: TaskState, to: TaskState) {
    match result {
        Err(TaskServiceError::Transition(IllegalTransition {
            from: got,
            to: reached,
        })) => {
            assert_eq!((got, reached), (from, to));
        }
        Err(error) => panic!("应该是非法转移，拿到 {error}"),
        Ok(_) => panic!("应该报非法转移"),
    }
}
