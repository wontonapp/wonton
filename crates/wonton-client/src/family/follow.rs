//! 跟随时钟：页面开着时按间隔重取，掉线先等连上。

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::FamilyLink;

/// 页面开着时多久重取一次：核心那边的请求、别人的批准都靠它跟上。
const POLL_INTERVAL: Duration = Duration::from_secs(5);

/// 连上家里服务器时取一次；掉线后页面开着就继续按间隔重试。
pub(super) async fn follow_home(link: std::sync::Weak<FamilyLink>) {
    loop {
        let Some(link) = link.upgrade() else { return };
        if link.available() {
            link.refresh(false);
            break;
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    loop {
        let Some(arc) = link.upgrade() else { return };
        if !arc.live.load(Ordering::SeqCst) {
            arc.following.store(false, Ordering::SeqCst);
            // 停下的一刻可能又有人进了页面：接着跟，别把新请求丢了。
            if arc.live.load(Ordering::SeqCst) {
                if arc
                    .following
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_err()
                {
                    return;
                }
                continue;
            }
            return;
        }
        tokio::time::sleep(POLL_INTERVAL).await;
        let Some(arc) = link.upgrade() else { return };
        if arc.live.load(Ordering::SeqCst) && arc.available() {
            arc.refresh(false);
        }
    }
}
