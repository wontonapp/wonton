//! 共用的聊天链路、按到达次序应答的受控核心和跨用例的断言夹具。

use std::future::Future;
use std::pin::Pin;
pub(super) use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
pub(super) use std::sync::atomic::Ordering;
pub(super) use std::time::Duration;

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
pub(super) use serde_json::Value;
use serde_json::json;
use tokio::runtime::Handle;
pub(super) use tokio::sync::mpsc;
pub(super) use tokio::sync::watch;
pub(super) use wonton_matrix::{OwnedRoomId, Vector};
pub(super) use wonton_protocol::{BackPagination, TimelineViewport};
use wonton_protocol::{PushMethod, TimelineTarget};

pub(super) use crate::chat::menu::Outbox;
use crate::chat::{ChatChannels, ChatLink, target::TimelineOpening};

pub(super) fn rig() -> (Arc<ChatLink>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let runtime = Handle::current();
    let (_, method) = watch::channel(PushMethod::default());
    let home = crate::home::HomeLink::new(
        runtime.clone(),
        crate::sharing::hub::bind(runtime.clone()).unwrap(),
        crate::home::Storage::open(dir.path(), dir.path()).unwrap(),
        crate::home::Network::DirectOnly,
        None,
        method.clone(),
    )
    .unwrap();
    let plugins =
        crate::plugins::PluginsLink::new(runtime.clone(), home.clone(), dir.path(), None, false);
    #[cfg(not(feature = "test-hooks"))]
    let card_success: crate::chat::CardSuccess = Arc::new(|_| {});
    #[cfg(feature = "test-hooks")]
    let card_success: crate::chat::CardSuccess = Arc::new(|_| Box::pin(async {}));
    let chat = ChatLink::new(
        runtime,
        home,
        "test-room-lifecycle",
        dir.path(),
        card_success,
        plugins,
        ChatChannels {
            view: None,
            confirmations: None,
            method,
            lock_screen: watch::channel(crate::lock_screen::Hidden::default()).1,
            app_lock: crate::app_lock::AppLockLink::new(dir.path()),
            session_out: watch::Sender::new(None),
            external: false,
            push_previews: Arc::new(crate::push::PushPreviews::open(dir.path())),
        },
    )
    .unwrap();
    (chat, dir)
}

pub(super) fn begin(chat: &Arc<ChatLink>, room: &str, thread: Option<&str>) -> TimelineOpening {
    chat.begin_timeline(&TimelineTarget {
        room_id: room.to_owned(),
        thread_root: thread.map(str::to_owned),
    })
    .unwrap()
}

/// 受控核心：数请求、按到达次序回不同的 Ready，第一笔可卡在响应前。
/// 接缝只替换会话获取（真 `MatrixSession` 要 login/whoami/SDK restore），请求本身走真实 CoreApi。
pub(super) struct OwnBotCore {
    pub(super) requests: AtomicUsize,
    pub(super) entered: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    pub(super) release_first: std::sync::Mutex<Option<tokio::sync::oneshot::Receiver<()>>>,
    first: Value,
    later: Value,
}

async fn own_bot_reply(State(core): State<Arc<OwnBotCore>>) -> (StatusCode, Json<Value>) {
    let arrival = core.requests.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(entered) = core.entered.lock().unwrap().take() {
        let _ = entered.send(());
    }
    let release = core.release_first.lock().unwrap().take();
    if let Some(release) = release.filter(|_| arrival == 1) {
        let _ = release.await;
    }
    let body = if arrival == 1 {
        &core.first
    } else {
        &core.later
    };
    (StatusCode::OK, Json(body.clone()))
}

pub(super) async fn own_bot_core(
    first: Value,
    later: Value,
) -> (String, Arc<OwnBotCore>, tokio::task::JoinHandle<()>) {
    let core = Arc::new(OwnBotCore {
        requests: AtomicUsize::new(0),
        entered: std::sync::Mutex::new(None),
        release_first: std::sync::Mutex::new(None),
        first,
        later,
    });
    let router = Router::new()
        .route(wonton_protocol::MY_PRIVATE_BOT_PATH, get(own_bot_reply))
        .with_state(core.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (base, core, server)
}

/// 服务器应答体；requester 固定成接缝里的本人，取数时会走真实的请求人校验。
pub(super) fn own_bot_body(plugin: &str, bot: &str, user: &str, room: &str) -> Value {
    json!({
        "requester_user_id": "@mia:test",
        "result": {
            "state": "ready",
            "bot": {"plugin_id": plugin, "bot": bot},
            "user_id": user,
            "home_room": room,
            "room_problem": null
        }
    })
}

pub(super) fn own_bot_identity(
    plugin: &str,
    bot: &str,
    user: &str,
    room: &str,
) -> wonton_protocol::OwnPrivateBotView {
    wonton_protocol::OwnPrivateBotView::Ready {
        bot: wonton_protocol::BotRef {
            plugin_id: plugin.into(),
            bot: bot.into(),
        },
        user_id: user.into(),
        home_room: Some(room.into()),
        room_problem: None,
    }
}

pub(super) type OwnBotFuture = Pin<
    Box<
        dyn Future<
                Output = Result<wonton_protocol::OwnPrivateBotView, wonton_protocol::OwnBotProblem>,
            > + Send,
    >,
>;

/// 装上接缝取数：每次 refresh 都按本人向受控核心发真 GET。
pub(super) fn install_own_bot_fetch(chat: &Arc<ChatLink>, base: &str) {
    let base = base.to_owned();
    let user = <&wonton_matrix::UserId>::try_from("@mia:test")
        .unwrap()
        .to_owned();
    let fetch: crate::chat::bots::OwnBotFetch = Arc::new(move || {
        let base = base.clone();
        let user = user.clone();
        Box::pin(async move { crate::plugins::PluginsLink::own_private_bot_at(&base, &user).await })
            as OwnBotFuture
    });
    *crate::chat::lock(&chat.bots.own_bot_fetch) = Some(fetch);
}

/// 等到 watch 里的本人身份等于服务器应答；比单次 `changed` 稳，不被中途的其它写入带偏。
pub(super) async fn wait_own_bot(
    watch: &mut tokio::sync::watch::Receiver<wonton_protocol::ChatViewModel>,
    expected: &wonton_protocol::OwnPrivateBotView,
) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let matched = watch.borrow_and_update().own_private_bot.as_ref() == Some(expected);
            if matched {
                return;
            }
            watch.changed().await.unwrap();
        }
    })
    .await
    .expect("own bot identity was not published");
}

pub(super) fn own_bot_ready() -> wonton_protocol::OwnPrivateBotView {
    wonton_protocol::OwnPrivateBotView::Ready {
        bot: wonton_protocol::BotRef {
            plugin_id: "app.whoami".into(),
            bot: "mia-bot".into(),
        },
        user_id: "@mia-bot:test".into(),
        home_room: None,
        room_problem: None,
    }
}

pub(super) fn own_bot_problem() -> wonton_protocol::OwnBotProblem {
    wonton_protocol::OwnBotProblem {
        category: wonton_protocol::OwnBotFailure::TransportUnavailable,
        kind: None,
        status: None,
        detail: "传输不可用".into(),
    }
}

/// 新作用域自己的身份，取值与 [`own_bot_ready`] 不同：保留断言才能区分"新身份还在"和"旧结果写进来"。
pub(super) fn new_scope_bot() -> wonton_protocol::OwnPrivateBotView {
    wonton_protocol::OwnPrivateBotView::Ready {
        bot: wonton_protocol::BotRef {
            plugin_id: "app.other".into(),
            bot: "other-bot".into(),
        },
        user_id: "@other-bot:new".into(),
        home_room: Some("!other:new".into()),
        room_problem: None,
    }
}

/// 断言新作用域的本人身份与问题字段都原样保留：看 watch 的实际内容，不用预期 None 或代数数字掩盖。
pub(super) fn assert_new_scope_preserved(
    watch: &mut tokio::sync::watch::Receiver<wonton_protocol::ChatViewModel>,
    stage: &str,
) {
    let view = watch.borrow_and_update();
    assert_eq!(
        view.own_private_bot,
        Some(new_scope_bot()),
        "stage: {stage}"
    );
    assert_eq!(view.own_private_bot_problem, Some(own_bot_problem()));
}
