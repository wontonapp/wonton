use tokio::runtime::Handle;
use tokio::sync::watch;
use wonton_protocol::{
    AppLockViewModel, ChatViewModel, FamilyViewModel, FriendsViewModel, HomeViewModel, PeersState,
    PeersViewModel, PluginsViewModel, PushMethod, ServersViewModel, SettingsViewModel,
};

use super::view::{friends_count, members_summary, settings_view};
use crate::scope::reuse;
use crate::servers::current_name;

pub(crate) struct SettingsLink {
    view: watch::Sender<SettingsViewModel>,
}

impl SettingsLink {
    // 订阅来源就是有这么多：home、chat、plugins、peers、servers、method 加上要通知的 view，收进结构体只是搬家。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        runtime: &Handle,
        mut home: watch::Receiver<HomeViewModel>,
        mut chat: watch::Receiver<ChatViewModel>,
        mut plugins: watch::Receiver<PluginsViewModel>,
        mut peers: watch::Receiver<PeersViewModel>,
        mut friends: watch::Receiver<FriendsViewModel>,
        mut family: watch::Receiver<FamilyViewModel>,
        mut servers: watch::Receiver<ServersViewModel>,
        mut method: watch::Receiver<PushMethod>,
        mut app_lock: watch::Receiver<AppLockViewModel>,
        mut lock_screen: watch::Receiver<crate::lock_screen::Hidden>,
        view: Option<watch::Sender<SettingsViewModel>>,
    ) -> Self {
        let compute = |home: &watch::Receiver<HomeViewModel>,
                       chat: &watch::Receiver<ChatViewModel>,
                       plugins: &watch::Receiver<PluginsViewModel>,
                       peers: &watch::Receiver<PeersViewModel>,
                       friends: &watch::Receiver<FriendsViewModel>,
                       family: &watch::Receiver<FamilyViewModel>,
                       servers: &watch::Receiver<ServersViewModel>,
                       method: &watch::Receiver<PushMethod>,
                       lock_screen: &watch::Receiver<crate::lock_screen::Hidden>,
                       app_lock: &watch::Receiver<AppLockViewModel>| {
            // 同一个 watch 不能同时借两份：发送方在两次 borrow 之间等写锁时，第二次 borrow 排在它后面，
            // 第一份又不会还，两个线程一起卡死。
            let peer_count = {
                let peers = peers.borrow();
                (peers.state == PeersState::Ready).then(|| peers.peers.len())
            };
            let chat = chat.borrow();
            settings_view(
                &home.borrow().status,
                current_name(&servers.borrow()),
                chat.encryption.recovery,
                *method.borrow(),
                &lock_screen.borrow(),
                &chat.push,
                plugins.borrow().core_upgrade.is_prompting(),
                peer_count,
                friends_count(&friends.borrow()),
                members_summary(&family.borrow()),
                &app_lock.borrow(),
            )
        };
        let view = reuse(
            view,
            compute(
                &home,
                &chat,
                &plugins,
                &peers,
                &friends,
                &family,
                &servers,
                &method,
                &lock_screen,
                &app_lock,
            ),
        );
        let sender = view.clone();
        runtime.spawn(async move {
            loop {
                tokio::select! {
                    changed = home.changed() => if changed.is_err() { break },
                    changed = chat.changed() => if changed.is_err() { break },
                    changed = plugins.changed() => if changed.is_err() { break },
                    changed = peers.changed() => if changed.is_err() { break },
                    changed = friends.changed() => if changed.is_err() { break },
                    changed = family.changed() => if changed.is_err() { break },
                    changed = servers.changed() => if changed.is_err() { break },
                    changed = method.changed() => if changed.is_err() { break },
                    changed = app_lock.changed() => if changed.is_err() { break },
                    changed = lock_screen.changed() => if changed.is_err() { break },
                }
                let next = compute(
                    &home,
                    &chat,
                    &plugins,
                    &peers,
                    &friends,
                    &family,
                    &servers,
                    &method,
                    &lock_screen,
                    &app_lock,
                );
                sender.send_if_modified(|view| {
                    let modified = *view != next;
                    *view = next;
                    modified
                });
            }
        });
        Self { view }
    }

    #[cfg(test)]
    pub(super) fn view(&self) -> SettingsViewModel {
        self.view.borrow().clone()
    }

    /// 换服务器时新作用域接着用这个发送端，壳的订阅不断（ADR-0042）。
    pub(crate) fn sender(&self) -> watch::Sender<SettingsViewModel> {
        self.view.clone()
    }
}
