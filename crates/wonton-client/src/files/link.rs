//! `FilesLink` 本体：字段、构造和释放，以及壳订阅的传输列表通道。字段在 `files` 的子模块之间共用，所以都开着 `pub(super)`。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::runtime::Handle;
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinHandle;
use wonton_protocol::{FileId, FileInfo, TransfersViewModel};

use super::follow_home::follow_home;
use super::opener::FileOpener;
use super::store::Store;
use super::stream::StreamServer;
use super::util::lock;
use crate::chat::ChatLink;
use crate::home::HomeLink;

/// 同时传几个：手机的上行有限，一起传谁也传不快。多的排队，状态也是传输中。
const MAX_PER_DIRECTION: usize = 2;

pub(crate) struct FilesLink {
    pub(super) runtime: Handle,
    pub(super) home: Arc<HomeLink>,
    pub(super) chat: Arc<ChatLink>,
    pub(super) store: Store,
    pub(super) downloads_dir: PathBuf,
    pub(super) opener: Mutex<Option<Arc<dyn FileOpener>>>,
    /// 在跑的传输。
    pub(super) workers: Mutex<HashMap<String, JoinHandle<()>>>,
    pub(super) uploads: Arc<Semaphore>,
    pub(super) downloads: Arc<Semaphore>,
    pub(super) cards: Mutex<HashMap<FileId, (Instant, FileInfo)>>,
    /// 卡片问过核心、服务器上的内容和手机上这份对不上的编号：卡片不再让直接打开，给重新下载。
    pub(super) stale: Mutex<HashSet<FileId>>,
    /// 上次对着服务器核对手机这份是什么时候：卡片常被重新取，核对最多隔 [`super::cards::CARD_TTL`] 一次。
    pub(super) checked: Mutex<HashMap<FileId, Instant>>,
    pub(super) stream: StreamServer,
}

impl FilesLink {
    pub(crate) fn new(
        runtime: Handle,
        home: Arc<HomeLink>,
        chat: Arc<ChatLink>,
        data_dir: &Path,
        view: Option<watch::Sender<TransfersViewModel>>,
    ) -> Arc<Self> {
        let link = Arc::new(Self {
            runtime: runtime.clone(),
            store: Store::open(
                data_dir.join("transfers.json"),
                data_dir.join("downloads"),
                view,
            ),
            downloads_dir: data_dir.join("downloads"),
            home: home.clone(),
            chat,
            opener: Mutex::new(None),
            workers: Mutex::new(HashMap::new()),
            uploads: Arc::new(Semaphore::new(MAX_PER_DIRECTION)),
            downloads: Arc::new(Semaphore::new(MAX_PER_DIRECTION)),
            cards: Mutex::new(HashMap::new()),
            stale: Mutex::new(HashSet::new()),
            checked: Mutex::new(HashMap::new()),
            stream: StreamServer::new(),
        });
        runtime.spawn(follow_home(Arc::downgrade(&link), home.subscribe()));
        link
    }

    /// 核心释放前调用，运行时关掉之前。
    pub(crate) fn close(&self) {
        self.store.close();
    }

    pub(crate) fn set_opener(&self, opener: Arc<dyn FileOpener>) {
        *lock(&self.opener) = Some(opener);
    }

    pub(super) fn opener(&self) -> Option<Arc<dyn FileOpener>> {
        lock(&self.opener).clone()
    }

    pub(crate) fn view(&self) -> TransfersViewModel {
        self.store.view()
    }

    /// 换服务器时新作用域接着用这个发送端，壳的订阅不断（ADR-0042）。
    pub(crate) fn sender(&self) -> watch::Sender<TransfersViewModel> {
        self.store.sender()
    }
}
