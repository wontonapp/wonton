//! 插件页面的连接本体：构造、ViewModel 的发布端和访问器，以及每个请求都经它取凭据的 [`api`](PluginsLink::api)。

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};

use reqwest::Client;
use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};
use wonton_protocol::{
    HomeStatus, InstallPreview, PluginProblem, PluginsViewModel, ProxySettings, StoreConfirmation,
    TabRef,
};

use super::api::{CoreApi, proxied_client};
use super::support::{follow_home, lock};
use super::{
    api, cache, core_upgrade, media, owner_secrets, registry_mirror, store_load, takeover,
};
use crate::home::HomeLink;
use crate::port_map::PortMapper;
use crate::scope::reuse;

/// `PluginsViewModel.problem` 是哪个请求留下的。
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Listing {
    Installed,
    Start(String),
}

pub(crate) struct PluginsLink {
    pub(super) runtime: Handle,
    pub(super) home: Arc<HomeLink>,
    pub(super) external: bool,
    pub(super) view: watch::Sender<PluginsViewModel>,
    /// 与 installed 同锁发布；Home 的新身份可能早于插件观察者撤下旧列表。
    pub(super) installed_server: Mutex<Option<String>>,
    pub(super) languages: Mutex<Vec<String>>,
    /// 本地代理的凭据每次启动都换；同一个代理上复用连接。
    pub(super) client: Mutex<Option<(ProxySettings, Client)>>,
    pub(super) images_dir: PathBuf,
    /// 计数和 `refreshing` 同锁发布，最后一次完成不能覆盖并发新请求的忙碌状态。
    pub(super) in_flight: Mutex<usize>,
    /// 主人打开过商店：隧道重新连上时也重新取它。
    pub(super) store_wanted: AtomicBool,
    pub(super) store_request: Mutex<store_load::Request>,
    pub(super) polling: AtomicBool,
    pub(super) foreground: AtomicBool,
    pub(super) active_page: Mutex<Option<TabRef>>,
    pub(super) poll_changed: Notify,
    /// `view.problem` 来自哪个请求。
    pub(super) problem_of: Mutex<Option<Listing>>,
    /// 已安装列表存在本机的位置。
    pub(super) installed_cache: PathBuf,
    /// 每次发起取已安装列表加一；只应用比已应用的更大的序号。卸载请求还没返回时轮询也在取列表，
    /// 旧响应晚到会把卸载掉的插件写回首页（盲测 #12），按发起顺序丢弃。
    pub(super) fetch_seq: AtomicU64,
    pub(super) applied_seq: AtomicU64,
    /// 每换一台服务器加一：之前发出的请求和任务，结果不再算数。
    pub(super) generation: AtomicU64,
    /// 每次取或改出网代理的设置加一：只有最后发起的那次能写 `view.egress`。
    pub(super) egress_epoch: AtomicU64,
    pub(super) upgrade: Mutex<core_upgrade::UpgradeLocal>,
    /// 服务器报过的版本：404 分“服务器太旧”时用，取不到就不判旧。
    pub(super) server_version: api::ServerVersion,
    /// 只有测试会关：升级状态的定时轮询会让请求在测试不控制的时刻 settle，盖不住观察者要看的先后顺序。
    pub(super) upgrade_polling_paused: AtomicBool,
    pub(super) registry: Mutex<registry_mirror::RegistryLocal>,
    pub(super) takeover: Mutex<takeover::Slot>,
    pub(super) owner_secrets: Mutex<owner_secrets::Local>,
    pub(super) starts: Mutex<HashMap<String, u64>>,
    pub(super) data_dir: PathBuf,
    /// 发起安装、升级时的预览，按插件 ID 记着：失败后重试要来源，聊天列表的安装行要 `has_bot`。做完被主人清掉时删。
    pub(super) previews: Mutex<HashMap<String, InstallPreview>>,
    /// 单项操作同时返回的确认，一次展示一条；批量更新的待决定项留在批次内。
    pub(super) confirmations: Mutex<VecDeque<StoreConfirmation>>,
    /// 插件端口在本机的同号映射（ADR-0072），结果写进 `view.port_mappings`。
    pub(super) ports: Arc<PortMapper>,
    /// 网页用摄像头/麦克风的记忆，结果写进 `view.media_grants`。
    pub(super) media: media::MediaGrants,
}

impl PluginsLink {
    pub(crate) fn new(
        runtime: Handle,
        home: Arc<HomeLink>,
        data_dir: &Path,
        view: Option<watch::Sender<PluginsViewModel>>,
        external: bool,
    ) -> Arc<Self> {
        let installed_cache = data_dir.join("installed-plugins.json");
        let server = home.view().server_id;
        let installed = server
            .as_deref()
            .and_then(|server| cache::load(&installed_cache, server));
        let view = reuse(
            view,
            PluginsViewModel {
                installed,
                actions: if external {
                    Vec::new()
                } else {
                    vec![
                        wonton_protocol::AppsAction::Store,
                        wonton_protocol::AppsAction::AddSource,
                    ]
                },
                ..PluginsViewModel::default()
            },
        );
        let ports = PortMapper::new(&runtime, home.clone(), data_dir, view.clone());
        let media = media::MediaGrants::new(data_dir, view.clone());
        let link = Arc::new(Self {
            runtime: runtime.clone(),
            home,
            external,
            view,
            installed_server: Mutex::new(server),
            languages: Mutex::new(Vec::new()),
            client: Mutex::new(None),
            images_dir: data_dir.join("plugin-images"),
            in_flight: Mutex::new(0),
            store_wanted: AtomicBool::new(false),
            store_request: Mutex::new(store_load::Request::default()),
            polling: AtomicBool::new(false),
            foreground: AtomicBool::new(true),
            active_page: Mutex::new(None),
            poll_changed: Notify::new(),
            problem_of: Mutex::new(None),
            installed_cache,
            fetch_seq: AtomicU64::new(0),
            applied_seq: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            egress_epoch: AtomicU64::new(0),
            upgrade: Mutex::new(core_upgrade::UpgradeLocal::default()),
            server_version: api::ServerVersion::default(),
            upgrade_polling_paused: AtomicBool::new(false),
            registry: Mutex::new(registry_mirror::RegistryLocal::default()),
            takeover: Mutex::new(takeover::Slot::default()),
            owner_secrets: Mutex::new(owner_secrets::Local::default()),
            starts: Mutex::new(HashMap::new()),
            data_dir: data_dir.to_owned(),
            previews: Mutex::new(HashMap::new()),
            confirmations: Mutex::new(VecDeque::new()),
            ports,
            media,
        });
        link.restore_core_upgrade();
        link.refresh_derived();
        runtime.spawn(follow_home(Arc::downgrade(&link)));
        link
    }

    pub(crate) fn view(&self) -> PluginsViewModel {
        self.view.borrow().clone()
    }

    pub(crate) fn is_external(&self) -> bool {
        self.external
    }

    pub(crate) fn view_for_server(&self, server: Option<&str>) -> PluginsViewModel {
        let installed_server = lock(&self.installed_server);
        let mut view = self.view.borrow().clone();
        if installed_server.as_deref() != server {
            view.installed = None;
        }
        view
    }

    #[cfg(test)]
    pub(crate) fn replace_view_for_test(&self, server: Option<String>, view: PluginsViewModel) {
        let mut installed_server = lock(&self.installed_server);
        *installed_server = server;
        self.view.send_replace(view);
    }

    /// 换服务器时新作用域接着用这个发送端，壳的订阅不断（ADR-0042）。
    pub(crate) fn sender(&self) -> watch::Sender<PluginsViewModel> {
        self.view.clone()
    }

    /// 调用方的运行时：聊天列表的安装行跟着插件状态走，也用它起订阅。
    pub(crate) fn runtime(&self) -> Handle {
        self.runtime.clone()
    }

    /// 现在记着的安装预览。
    pub(crate) fn previews(&self) -> HashMap<String, InstallPreview> {
        self.previews
            .lock()
            .expect("the previews lock never panics")
            .clone()
    }

    pub(crate) fn subscribe(&self) -> watch::Receiver<PluginsViewModel> {
        self.view.subscribe()
    }

    pub(crate) fn api(&self) -> Result<CoreApi, PluginProblem> {
        let home = self.home.view();
        // 还没配对：这不是连接失败，是还缺配对。壳据此引导去配对，配对后再取。
        if home.status == HomeStatus::NotConfigured {
            return Err(api::not_paired());
        }
        // 已知隧道不通就立刻失败，不等超时。
        if self.home.tunnel_outage().is_some() {
            return Err(api::not_connected());
        }
        let proxy = home.proxy.ok_or_else(api::not_connected)?;
        let base = self.home.core_url().ok_or_else(api::not_connected)?;
        let client = {
            let mut cached = lock(&self.client);
            match cached.as_ref() {
                Some((settings, client)) if *settings == proxy => client.clone(),
                _ => {
                    let client = proxied_client(&proxy)?;
                    *cached = Some((proxy, client.clone()));
                    client
                }
            }
        };
        let languages = lock(&self.languages)
            .iter()
            .filter(|tag| tag.is_ascii())
            .cloned()
            .collect::<Vec<_>>()
            .join(",");
        self.server_version
            .seed(lock(&self.upgrade).running_version());
        Ok(CoreApi {
            version: self.server_version.clone(),
            base,
            client,
            languages,
        })
    }

    // 商店查询、插件详情和各设置项的 API 在 [`store_api`](self::store_api)。
}
