use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use wonton_protocol::{BotRef, ChainError, ChainLimits, ChainTurnGrant, ChainTurnReport};

use super::super::{ChainLedgerError, ChainLimitEvent, Chains};

pub fn bot(plugin: &str, name: &str) -> BotRef {
    BotRef {
        plugin_id: plugin.to_owned(),
        bot: name.to_owned(),
    }
}

pub struct Harness {
    _dir: tempfile::TempDir,
    pub path: PathBuf,
    pub chains: Chains,
    pub events: Arc<Mutex<Vec<ChainLimitEvent>>>,
}

pub fn harness() -> Harness {
    harness_with(ChainLimits::default())
}

pub fn harness_with(limits: ChainLimits) -> Harness {
    let dir = tempfile::tempdir().expect("临时目录");
    let path = dir.path().join("agent-chains.json");
    let chains = Chains::open(&path, limits).expect("打开账本");
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    chains.on_limit_event(Arc::new(move |event| {
        sink.lock().expect("事件锁").push(event.clone())
    }));
    Harness {
        _dir: dir,
        path,
        chains,
        events,
    }
}

pub fn start(
    h: &Harness,
    bot: &BotRef,
    session: &str,
    sender: &str,
    event_id: &str,
) -> Result<ChainTurnGrant, ChainLedgerError> {
    start_as(h, bot, session, sender, event_id, None, sender)
}

/// `mentioner` 是说话人是链上 Bot 时的那个 Bot，`chain_user` 是链代表的人（第 8 块）。
pub fn start_as(
    h: &Harness,
    bot: &BotRef,
    session: &str,
    sender: &str,
    event_id: &str,
    mentioner: Option<BotRef>,
    chain_user: &str,
) -> Result<ChainTurnGrant, ChainLedgerError> {
    h.chains.start_turn(
        bot.clone(),
        ChainTurnReport::Start {
            session: session.to_owned(),
            room: "!r:home.example".to_owned(),
            thread: None,
            sender: sender.to_owned(),
            event_id: event_id.to_owned(),
        },
        mentioner,
        chain_user.to_owned(),
    )
}

/// 链上的 `mentioner` 发了一条点名 `bot` 的消息（第 8 块登记唤醒标签），`bot` 凭它报 start 进链。
pub fn join(
    h: &Harness,
    chain: &str,
    mentioner: &BotRef,
    bot: &BotRef,
    session: &str,
    event_id: &str,
) -> Result<ChainTurnGrant, ChainLedgerError> {
    h.chains.bind_event(event_id, chain).expect("绑唤醒");
    let sender = format!("@bot-{}:home.example", mentioner.bot);
    start_as(
        h,
        bot,
        session,
        &sender,
        event_id,
        Some(mentioner.clone()),
        "@alex",
    )
}

pub fn rejected(error: &ChainLedgerError) -> &ChainError {
    match error {
        ChainLedgerError::Rejected(rejection) => rejection,
        other => panic!("应是线上拒绝，却是 {other}"),
    }
}
