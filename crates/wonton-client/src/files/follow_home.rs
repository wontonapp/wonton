//! 跟着家里的连接接着传暂停的传输。

use std::sync::Weak;
use std::time::Duration;

use tokio::sync::watch;
use wonton_protocol::{HomeStatus, HomeViewModel};

use super::FilesLink;

/// 暂停的传输多久再试一次：隧道的状态有时看不出某条流断了。
pub(super) const RETRY: Duration = Duration::from_secs(30);

/// 跟着家里的连接：连上了就接着传。还有暂停的传输而隧道断着时，隔一会儿主动检查连接：本地代理的连接断了要有人用才会重连。
/// 先看现在的状态再等变化：订阅之前就连上的话（换了服务器、重开了作用域），只等变化要多等一轮。
pub(super) async fn follow_home(link: Weak<FilesLink>, mut home: watch::Receiver<HomeViewModel>) {
    loop {
        let connected = home.borrow_and_update().status == HomeStatus::Connected;
        let Some(link) = link.upgrade() else {
            return;
        };
        if connected {
            link.resume();
        } else if !link.store.paused().is_empty() {
            link.home.foregrounded();
        }
        let changed = tokio::select! {
            changed = home.changed() => changed.is_ok(),
            () = tokio::time::sleep(RETRY) => true,
        };
        if !changed {
            return;
        }
    }
}
