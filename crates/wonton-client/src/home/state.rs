//! 共享状态：字段、构造和锁。字段的读写都在这里把关，其他模块经 [`HomeLink`] 的方法拿视图和锁。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
use std::time::Instant;

use iroh::SecretKey;
use tokio::runtime::Handle;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinHandle;
use url::Url;
use wonton_l10n::l10n;
use wonton_protocol::{
    ConnectionDetails, CoreError, HomeStatus, HomeViewModel, PushMethod, RelaySettingsView,
};
use wonton_tunnel::TunnelClient;

use crate::l10n::{CATALOG, language};
use crate::scope::reuse;

use super::Network;
use super::background;
#[cfg(feature = "test-hooks")]
use super::bind;
use super::connection::Tracker;
use super::establish;
use super::link::Link;
use super::pairing;
use super::path_settings;
use super::quality::Quality;
use super::relays;
use super::storage::Storage;
use super::ticket::Ticket;

pub(crate) struct HomeLink {
    pub(crate) runtime: Handle,
    pub(crate) hub: Arc<wonton_tunnel::sharing::ProxyHub>,
    pub(crate) storage: Storage,
    pub(crate) device_key: SecretKey,
    pub(crate) network: Network,
    pub(crate) view: watch::Sender<HomeViewModel>,
    pub(crate) ticket: std::sync::Mutex<Option<String>>,
    pub(crate) core_url: std::sync::Mutex<Option<Url>>,
    pub(crate) link: Mutex<Option<Link>>,
    pub(crate) lifecycle_client: std::sync::Mutex<Option<TunnelClient>>,
    pub(crate) tracker: std::sync::Mutex<Tracker>,
    pub(crate) quality: std::sync::Mutex<Quality>,
    pub(crate) recount: watch::Sender<()>,
    /// 上次把每包变化的计数写进主 ViewModel 的时间。
    pub(crate) stats_at: std::sync::Mutex<Option<Instant>>,
    /// 合成的后台状态：App 在后台且没有网页媒体在放。为真时不探测、不自动重连。
    pub(crate) background: watch::Sender<bool>,
    /// App 自己报的可见性。
    pub(crate) app_backgrounded: AtomicBool,
    /// 插件网页的音频在放：退到后台也保持探测和自动重连。
    pub(crate) page_media: AtomicBool,
    /// 收新消息的方式是保持连接（ADR-0003）：壳的前台服务让进程和隧道在后台活着，核心不停探测和自动重连。
    pub(crate) keep_connection: AtomicBool,
    /// 代理 TUN 的假地址是否排除出选路，绑定的时候读这个缓存，不读盘（文件仍是真相，换作用域时重建）。
    pub(crate) fake_ip_exclusion: AtomicBool,
    /// 媒体停下后延迟释放保活的任务，重新播放时取消。
    pub(crate) media_release: std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// 每次媒体状态变化加一。释放任务醒来后只认自己那次，被后来的播放抢先时不覆盖。
    pub(crate) media_generation: AtomicU64,
    /// 中继表设置的最近一份核心快照和作废在途回应的代数（ADR-0048）。
    pub(crate) relays: std::sync::Mutex<relays::RelaysState>,
    /// 定时检查开着。只有测试会关：要证明重连是某个动作促成的，不是碰巧赶上下一次检查。
    pub(crate) periodic_checks: watch::Sender<bool>,
    /// 每来一次网络变化加一，合并连着来的回调。
    pub(crate) network_changes: AtomicU64,
    /// 服务端现在的地址还没取到：最早一次失败起为真，取到就清掉，断开期间保持。
    pub(crate) addresses_stale: AtomicBool,
    /// 当前取地址的任务。重连时取消旧的，同一时刻只跑一个。
    pub(crate) address_refresh: std::sync::Mutex<Option<JoinHandle<()>>>,
    /// 第几次配对。旧一次的看门线程和迟到的结果只认自己那次，不盖掉后来的配对。
    pub(crate) pair_attempt: AtomicU64,
    /// 配对进度与失败说明的语言无关事实，同步更新对应的视图。
    pub(crate) pairing_state: std::sync::Mutex<pairing::PairingState>,
    /// 上次整个重建 endpoint 的时间。触发点照它限流，网络真断时不跟着失败的检查连环重建。
    pub(crate) endpoint_rebuilt_at: std::sync::Mutex<Option<Instant>>,
    /// 正在跑的配对任务。取消时中止它：被放弃的配对不该在后台继续连到自己的时限。
    pub(crate) pairing_task: std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// 第几次换连接。旧的一次还在退避重试时，新的一次接手，旧的到点自己退出。
    pub(crate) establishing: AtomicU64,
    /// 叫醒在退避里等着的建连：主人点“重试”、回到前台、网络变了。
    pub(crate) establish_wake: tokio::sync::Notify,
    /// 换掉的旧连接上已经断开过的次数：每条连接的隧道客户端从零数，连接详情要的是这台服务器的。
    pub(crate) carried_disconnects: AtomicU32,
    /// 连接没建起来时最近一次的原因和第几次失败；建起来就清掉。
    pub(crate) unlinked: std::sync::Mutex<Option<(establish::SetupFailure, u32)>>,
    /// 这台进程连上过没有：只有还没连上过时才发冷启动的握手名额。
    pub(crate) ever_connected: AtomicBool,
    /// 冷启动还剩几次拨号可以慢慢等（见 [`establish::COLD_DIALS`]），连同拨号时限一起交给隧道客户端。
    pub(crate) cold_dials: Arc<AtomicU32>,
    #[cfg(feature = "test-hooks")]
    pub(crate) test_hooks: bind::TestHooks,
}

impl HomeLink {
    /// 读取设备密钥；上次连过服务器时自动重连。
    pub(crate) fn new(
        runtime: Handle,
        hub: Arc<wonton_tunnel::sharing::ProxyHub>,
        storage: Storage,
        network: Network,
        view: Option<watch::Sender<HomeViewModel>>,
        push_method: watch::Receiver<PushMethod>,
    ) -> Result<Arc<Self>, CoreError> {
        let device_key = storage.device_key()?;
        tracing::info!(device_id = %device_key.public(), "device identity of this phone");
        let saved = storage.ticket()?;
        let view = reuse(
            view,
            HomeViewModel {
                device_id: device_key.public().to_string(),
                server_id: None,
                status: HomeStatus::NotConfigured,
                path: None,
                current_relay: None,
                relays: RelaySettingsView::default(),
                notice: None,
                details: ConnectionDetails::default(),
                proxy: None,
                web_url: None,
                pairing: None,
                invite: None,
                keep_connection: false,
                just_recovered: false,
            },
        );
        let fake_ip_exclusion = path_settings::exclude_fake_ip(storage.root());
        let home = Arc::new(Self {
            runtime,
            hub,
            storage,
            device_key,
            network,
            view,
            ticket: std::sync::Mutex::new(None),
            core_url: std::sync::Mutex::new(None),
            link: Mutex::new(None),
            lifecycle_client: std::sync::Mutex::new(None),
            tracker: std::sync::Mutex::default(),
            quality: std::sync::Mutex::default(),
            recount: watch::Sender::new(()),
            stats_at: std::sync::Mutex::new(None),
            background: watch::Sender::new(false),
            app_backgrounded: AtomicBool::new(false),
            page_media: AtomicBool::new(false),
            fake_ip_exclusion: AtomicBool::new(fake_ip_exclusion),
            keep_connection: AtomicBool::new(false),
            media_release: std::sync::Mutex::new(None),
            media_generation: AtomicU64::new(0),
            relays: std::sync::Mutex::default(),
            periodic_checks: watch::Sender::new(true),
            network_changes: AtomicU64::new(0),
            addresses_stale: AtomicBool::new(false),
            address_refresh: std::sync::Mutex::default(),
            pair_attempt: AtomicU64::new(0),
            pairing_state: std::sync::Mutex::default(),
            endpoint_rebuilt_at: std::sync::Mutex::new(None),
            pairing_task: std::sync::Mutex::new(None),
            establishing: AtomicU64::new(0),
            establish_wake: tokio::sync::Notify::new(),
            carried_disconnects: AtomicU32::new(0),
            unlinked: std::sync::Mutex::new(None),
            ever_connected: AtomicBool::new(false),
            cold_dials: Arc::new(AtomicU32::new(0)),
            #[cfg(feature = "test-hooks")]
            test_hooks: bind::TestHooks::default(),
        });
        home.runtime.spawn(background::follow_keep_connection(
            Arc::downgrade(&home),
            home.subscribe(),
            push_method,
        ));
        if let Some(text) = saved {
            // 只有校验过的连接信息才会被保存，读出来不合法说明存储坏了。
            let ticket = Ticket::parse(&text).map_err(|reason| CoreError::Storage {
                reason: l10n!(CATALOG, language(), "home-ticket-corrupt", reason = reason),
            })?;
            home.start(text, ticket);
        }
        Ok(home)
    }

    pub(crate) fn view(&self) -> HomeViewModel {
        self.view.borrow().clone()
    }

    /// 换服务器时新作用域接着用这个发送端，壳的订阅不断（ADR-0042）。
    pub(crate) fn sender(&self) -> watch::Sender<HomeViewModel> {
        self.view.clone()
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<HomeViewModel> {
        self.view.subscribe()
    }

    pub(super) fn lock_lifecycle_client(&self) -> std::sync::MutexGuard<'_, Option<TunnelClient>> {
        self.lifecycle_client
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn lock_tracker(&self) -> std::sync::MutexGuard<'_, Tracker> {
        self.tracker
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn lock_quality(&self) -> std::sync::MutexGuard<'_, Quality> {
        self.quality
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn lock_ticket(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.ticket
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn lock_stats_at(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        self.stats_at
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 测试里直接给出连接状态，不必真的建连。
    #[cfg(test)]
    pub(crate) fn set_status_for_test(&self, status: HomeStatus) {
        self.view.send_modify(|view| view.status = status);
    }
}
