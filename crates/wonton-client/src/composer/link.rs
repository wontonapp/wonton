//! 组件本体：共享状态、订阅推给壳，以及改状态、存盘的固定套路。

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;
use wonton_protocol::{AttachmentState, ComposerMention, ComposerViewModel, CoreError};

use super::state::State;
use super::store::Disk;
use super::uplink::Uplink;

pub(crate) struct ComposerLink {
    pub(super) runtime: Handle,
    pub(super) uplink: Arc<dyn Uplink>,
    pub(super) disk: Disk,
    pub(super) inner: Mutex<Inner>,
}

#[derive(Default)]
pub(super) struct Inner {
    pub(super) state: State,
    /// 壳订阅过的房间。
    pub(super) views: HashMap<String, watch::Sender<ComposerViewModel>>,
    /// 每个附件的上传任务，按附件的标识。
    pub(super) workers: HashMap<String, JoinHandle<()>>,
    /// 在跑的发送任务，按房间：叫醒它看看队首能不能发了。
    pub(super) senders: HashMap<String, Arc<Notify>>,
    /// 正在交给发送队列的待发消息：这时候不能取消，交出去的那几条已经在 SDK 手里。
    pub(super) handing: HashSet<String>,
    /// @ 列表的候选，按房间；由聊天那边跟着成员和 Bot 名单补。
    pub(super) mentions: HashMap<String, Vec<ComposerMention>>,
    /// 假数据入口（`ui-fake`）下，下次放进附件区的东西要标成上传失败的房间。
    pub(super) fail_next: HashSet<String>,
    /// 假数据入口（`ui-fake`）下，界面测试叫停的那间：下一张照片进附件区以后在这里等，等的一头在下面。
    pub(super) holds: HashMap<String, std::sync::mpsc::Receiver<()>>,
    /// 上面那些叫停的放手一头，[`ComposerLink::release_held_for_test`] 用它把等着的放走。
    pub(super) hold_releases: HashMap<String, std::sync::mpsc::Sender<()>>,
}

impl Inner {
    fn view(&self, room: &str) -> ComposerViewModel {
        self.state
            .view(room, self.mentions.get(room).map_or(&[], Vec::as_slice))
    }
}

impl ComposerLink {
    /// 读回上次的附件区和待发消息：没传完的接着传，待发的接着发。
    pub(crate) fn new(runtime: Handle, uplink: Arc<dyn Uplink>, dir: &Path) -> Arc<Self> {
        let disk = Disk::new(dir.join("composer"));
        let state = disk.load();
        let link = Arc::new(Self {
            runtime,
            uplink,
            disk,
            inner: Mutex::new(Inner {
                state,
                ..Inner::default()
            }),
        });
        let (pending, rooms) = {
            let inner = link.lock();
            let pending: Vec<(String, String)> = inner
                .state
                .rooms
                .iter()
                .flat_map(|(room_id, room)| {
                    room.tray
                        .iter()
                        .chain(room.outgoing.iter().flat_map(|outgoing| &outgoing.items))
                        .filter(|item| item.is_pending())
                        .map(|item| (room_id.clone(), item.id.clone()))
                })
                .collect();
            let rooms: Vec<String> = inner.state.rooms.keys().cloned().collect();
            (pending, rooms)
        };
        for (room, id) in pending {
            link.start_worker(&room, &id);
        }
        for room in rooms {
            link.kick(&room);
        }
        link
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn subscribe(&self, room: &str) -> watch::Receiver<ComposerViewModel> {
        let mut inner = self.lock();
        let view = inner.view(room);
        inner
            .views
            .entry(room.to_owned())
            .or_insert_with(|| watch::Sender::new(view))
            .subscribe()
    }

    pub(super) fn publish(inner: &Inner, room: &str) {
        if let Some(sender) = inner.views.get(room) {
            let view = inner.view(room);
            sender.send_if_modified(|current| {
                let changed = *current != view;
                *current = view;
                changed
            });
        }
    }

    /// 改状态、存盘、推给壳。主人的操作要知道存没存上，返回存盘的结果。
    pub(super) fn change<R>(
        &self,
        room: &str,
        f: impl FnOnce(&mut State) -> R,
    ) -> (R, Result<(), CoreError>) {
        let mut inner = self.lock();
        let result = f(&mut inner.state);
        inner.state.prune(room);
        let saved = self.disk.save(&inner.state);
        Self::publish(&inner, room);
        (result, saved)
    }

    /// 后台任务的状态变化：存不上只记日志，内存里的状态照常往下走。
    pub(super) fn record(&self, room: &str, f: impl FnOnce(&mut State)) {
        if let ((), Err(error)) = self.change(room, f) {
            tracing::warn!(%error, "could not save the composer");
        }
    }

    /// 只推给壳不存盘：上传进度变得很频繁，重启后反正从头算。失败是等主人处理的稳定态，进度和等联网不能把它盖掉
    /// （重试走 [`restart`](Self::restart)，先把状态改成上传中再起 worker）。
    pub(super) fn show(&self, room: &str, id: &str, state: AttachmentState) {
        let mut inner = self.lock();
        let Some(item) = inner.state.item_mut(room, id) else {
            return;
        };
        if matches!(item.state, AttachmentState::Failed { .. }) {
            return;
        }
        item.state = state;
        Self::publish(&inner, room);
    }
}
