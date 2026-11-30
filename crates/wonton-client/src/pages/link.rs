//! 页面链本身：构造时读本机配置，之后的改动都经它的写入路径。

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use tokio::runtime::Handle;
use tokio::sync::watch;
use wonton_matrix::MatrixSession;

use super::*;

pub(crate) struct PagesLink {
    pub(super) runtime: Handle,
    pub(super) home: watch::Receiver<HomeViewModel>,
    /// 连家里的服务器要的地址和代理（Bot 钉页 API 用）。
    pub(super) home_link: Arc<HomeLink>,
    pub(super) plugins: Arc<PluginsLink>,
    pub(super) plugins_view: watch::Receiver<PluginsViewModel>,
    /// 聊天链的视图：Bot 列表和它们的网页就绪状态从这里镜像。
    pub(super) chat: watch::Receiver<ChatViewModel>,
    pub(super) path: PathBuf,
    pub(super) view: watch::Sender<PagesViewModel>,
    pub(super) state: Mutex<PagesState>,
    pub(super) writing: Mutex<()>,
    /// 登录着的会话（chat 喂）：账号数据跟着它读写。
    pub(super) session: watch::Receiver<Option<Arc<MatrixSession>>>,
    /// 写账号数据没同步上的原因；写成了清掉，recompute 拿去显示。
    pub(super) sync_problem: watch::Sender<Option<String>>,
    /// 本机改了还没写上账号数据：登录后推，服务器来的变化也让位。
    pub(super) dirty: AtomicBool,
    /// 先读取账号偏好，再允许把自动推导的默认入口写回，避免新设备冲掉旧设备的选择。
    pub(super) layout_ready: AtomicBool,
    /// 账号数据的同步任务；换了会话就换掉旧的。
    pub(super) sync_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// 自身的弱引用：`&self` 方法里起往账号数据推的任务要用；构造完才填得上。
    pub(super) weak: Mutex<std::sync::Weak<PagesLink>>,
    /// 跑着的 widget 驱动（ADR-0096）。
    pub(super) widgets: widget::Sessions,
}

impl PagesLink {
    #[allow(clippy::too_many_arguments)] // 链路和会话通道都是调用方已有的，逐个传入只是接线。
    pub(crate) fn new(
        runtime: Handle,
        home: Arc<HomeLink>,
        plugins: Arc<PluginsLink>,
        data_dir: &Path,
        view: Option<watch::Sender<PagesViewModel>>,
        session: watch::Receiver<Option<Arc<MatrixSession>>>,
        chat: watch::Receiver<ChatViewModel>,
    ) -> Arc<Self> {
        let path = data_dir.join(LAYOUT_FILE);
        let home_view = home.view();
        let (config, mut read_problem) = match read_file(&path) {
            Ok(config) => (config, None),
            Err(error) => {
                let mut config = default_file(home_view.server_id.clone());
                config.my_apps_initialized = true;
                (config, Some(file_problem(error)))
            }
        };
        let server_changed =
            home_view.server_id.is_some() && config.server_id != home_view.server_id;
        let mut config = config;
        let mut problem = None;
        normalize_for_server(&mut config, home_view.server_id.clone());
        if server_changed {
            match persist(&path, &config) {
                Ok(()) => read_problem = None,
                Err(error) => problem = Some(storage_problem(&error)),
            }
        }
        let tab = config.bar.first().cloned().unwrap_or(BarEntry::Agent);
        let state = PagesState {
            config,
            problem,
            read_problem,
            action_problem: None,
            stack: Vec::new(),
            content: HashMap::new(),
            paired: home_view.server_id.is_some(),
            tab,
            bar_full: false,
            failures: HashMap::new(),
            reloads: HashMap::new(),
            uninstalled: Vec::new(),
            previous_plugins: None,
            connected: matches!(home_view.status, HomeStatus::Connected),
            attention: HashSet::new(),
            panel_selected: None,
            rooms: HashMap::new(),
            bot_pins: Vec::new(),
            bot_pin_consents: Vec::new(),
            core_url: home.core_url(),
            pins_problem: None,
            media_prompt: None,
            widget: None,
            bots: Vec::new(),
        };
        let sync_problem = watch::Sender::new(None);
        let link = Arc::new(Self {
            runtime: runtime.clone(),
            home: home.subscribe(),
            home_link: home.clone(),
            plugins_view: plugins.subscribe(),
            plugins,
            chat,
            path,
            view: reuse(view, empty_view()),
            state: Mutex::new(state),
            writing: Mutex::new(()),
            session,
            sync_problem,
            dirty: AtomicBool::new(false),
            layout_ready: AtomicBool::new(false),
            sync_task: Mutex::new(None),
            weak: Mutex::new(std::sync::Weak::new()),
            widgets: widget::Sessions::default(),
        });
        *lock(&link.weak) = Arc::downgrade(&link);
        link.recompute();
        link.spawn_watchers();
        link
    }

    pub(crate) fn view(&self) -> PagesViewModel {
        self.view.borrow().clone()
    }

    /// 换服务器时新作用域接着用这个发送端，壳的订阅不断（ADR-0042）。
    pub(crate) fn sender(&self) -> watch::Sender<PagesViewModel> {
        self.view.clone()
    }
}
