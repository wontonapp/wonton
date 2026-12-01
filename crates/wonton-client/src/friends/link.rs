//! 构造好友链接、对外订阅 ViewModel。

use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::sync::watch::Sender as WatchSender;
use wonton_protocol::{CoreError, FriendsState, FriendsViewModel};

use super::FriendsLink;
use super::local;
use crate::chat::ChatLink;
use crate::home::HomeLink;
use crate::l10n::text;
use crate::scope::reuse;

impl FriendsLink {
    pub(crate) fn new(
        handle: Handle,
        home: Arc<HomeLink>,
        chat: Arc<ChatLink>,
        dir: &Path,
        view: Option<WatchSender<FriendsViewModel>>,
    ) -> Result<Arc<Self>, CoreError> {
        let local = local::Local::open(dir).map_err(|error| CoreError::Storage {
            reason: text(
                "friends-local-open",
                &[("reason", error.to_string().into())],
            ),
        })?;
        let initial = FriendsViewModel {
            state: FriendsState::Loading,
            friends: Vec::new(),
            incoming: Vec::new(),
            outgoing: Vec::new(),
            blocked: Vec::new(),
            can_block_federation: false,
            public_access_off: false,
            my_link: None,
        };
        Ok(Arc::new(Self {
            handle,
            home,
            chat,
            dir: dir.to_owned(),
            view: reuse(view, initial),
            client: Mutex::new(None),
            queue: tokio::sync::Mutex::default(),
            local: Mutex::new(local),
            listed: AtomicBool::new(false),
            server_scope: AtomicBool::new(true),
        }))
    }

    pub(crate) fn sender(&self) -> WatchSender<FriendsViewModel> {
        self.view.clone()
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<FriendsViewModel> {
        self.view.subscribe()
    }
}
