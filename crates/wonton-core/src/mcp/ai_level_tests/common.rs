//! 各行为子模块共用的夹具：角色、成员、Bot 轮次和确认卡片。

use super::*;

pub(in crate::mcp) fn caller(name: &str, keeper: BotKeeper) -> Caller {
    Caller::for_bot(
        PluginId::parse(AGENT).unwrap(),
        None,
        name.to_owned(),
        keeper,
    )
}

/// alice 的私人 Bot，这一轮是 alice 自己在说（请求头核对过）。
pub(in crate::mcp) fn alice_speaking() -> Caller {
    let mut alice = caller(
        "alice-bot",
        BotKeeper::User {
            username: "alice".into(),
        },
    );
    alice.sender = Some(super::TurnSender::Local("@alice:wonton.localhost".into()));
    alice
}

pub(in crate::mcp) fn permissions(ai: AiLevel, shared_bots: bool) -> Permissions {
    Permissions {
        open_apps: AppScope::All,
        ai,
        shared_bots,
        ..Permissions::strictest()
    }
}

pub(in crate::mcp) fn role(s: &Setup, name: &str, ai: AiLevel, shared_bots: bool) -> String {
    s.bus
        .people
        .get()
        .unwrap()
        .roles
        .create(&RoleDraft {
            name: name.to_owned(),
            permissions: permissions(ai, shared_bots),
        })
        .unwrap()
        .id
}

pub(in crate::mcp) fn member(s: &Setup, username: &str, role_id: &str) {
    s.members
        .invite(MemberRecord {
            invited_by: None,
            role_id: role_id.to_owned(),
            ..MemberRecord::for_test(username)
        })
        .unwrap();
}

pub(in crate::mcp) async fn notes() -> Setup {
    setup(Engine::unreachable_for_test(), Duration::from_secs(30)).await
}

pub(in crate::mcp) async fn save_setup() -> (Setup, Fixture, PathBuf) {
    let s = notes().await;
    let fixture = Fixture::new();
    s.bus.attach_files(fixture.files.clone());
    fs::create_dir_all(fixture.shares_dir.join("music")).unwrap();
    let id = PluginId::parse(AGENT).unwrap();
    let outbox = s.bus.plugins.app_data_dir(&id).join("outbox");
    fs::create_dir_all(&outbox).unwrap();
    (s, fixture, outbox)
}

pub(in crate::mcp) async fn names(s: &Setup, caller: &Caller) -> Vec<String> {
    s.bus
        .tools(caller)
        .await
        .into_iter()
        .map(|tool| tool.name.to_string())
        .collect()
}

pub(in crate::mcp) fn attach_ledger(s: &Setup) -> Arc<Chains> {
    let chains = AgentChains::for_test(s.dir.path()).unwrap();
    s.bus.attach_agent_chains(chains);
    s.bus.agent_chains().unwrap().ledger().clone()
}

pub(in crate::mcp) fn start_turn(ledger: &Chains, bot: &BotRef, sender: &str, session: &str) {
    let report = ChainTurnReport::Start {
        session: session.to_owned(),
        room: format!("!room-{session}:test"),
        thread: None,
        sender: sender.to_owned(),
        event_id: format!("$event-{session}:test"),
    };
    ledger
        .start_turn(bot.clone(), report, None, sender.to_owned())
        .unwrap();
}

pub(in crate::mcp) async fn wait_card(s: &Setup, recipient: Option<&str>) -> ConfirmationCard {
    let mut changes = s.bus.confirmations().subscribe();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(card) = s.bus.confirmations().list(recipient).0.into_iter().next() {
                return card;
            }
            changes.changed().await.unwrap();
        }
    })
    .await
    .expect("confirmation was not created")
}

pub(in crate::mcp) const BOT1: &str = "@agent-bot1:wonton.localhost";
pub(in crate::mcp) const BOT2: &str = "@agent-bot2:wonton.localhost";

/// 同一个归属人的两个 Bot：Bot1 说话，Bot2 被叫。
pub(in crate::mcp) fn two_bots(s: &Setup, keeper: &str) {
    let keeper = BotKeeper::User {
        username: keeper.to_owned(),
    };
    s.manager.bot_records_for_test(
        &PluginId::parse(AGENT).unwrap(),
        &[
            ("bot1", BOT1, keeper.clone(), "token-1"),
            ("bot2", BOT2, keeper, "token-2"),
        ],
    );
}

pub(in crate::mcp) fn bot(name: &str) -> BotRef {
    BotRef {
        plugin_id: AGENT.into(),
        bot: name.into(),
    }
}

pub(in crate::mcp) fn report(session: &str, sender: &str) -> ChainTurnReport {
    ChainTurnReport::Start {
        session: session.into(),
        room: format!("!room-{session}:test"),
        thread: None,
        sender: sender.into(),
        event_id: format!("$event-{session}:test"),
    }
}

/// Bot1 被叫起来办事时又叫了 Bot2，返回 Bot2 这一轮所在的链。
pub(in crate::mcp) fn bot_mentioned_by_bot(ledger: &Chains, initiator: &str) -> String {
    let first = ledger
        .start_turn(
            bot("bot1"),
            report("s-1", initiator),
            None,
            initiator.to_owned(),
        )
        .unwrap();
    ledger.bind_event("$event-s-2:test", &first.chain).unwrap();
    ledger
        .start_turn(
            bot("bot2"),
            report("s-2", BOT1),
            Some(bot("bot1")),
            initiator.to_owned(),
        )
        .unwrap()
        .chain
}

pub(in crate::mcp) fn bot2_caller(keeper: &str) -> Caller {
    caller(
        "bot2",
        BotKeeper::User {
            username: keeper.into(),
        },
    )
}

pub(in crate::mcp) fn with_reported_sender(mut caller: Caller, s: &Setup, sender: &str) -> Caller {
    let mut headers = hyper::HeaderMap::new();
    headers.insert(
        axum::http::header::HeaderName::from_static("x-wonton-on-behalf-of"),
        sender.parse().unwrap(),
    );
    caller.sender = super::server::turn_sender(&s.bus, &caller, Some(&headers));
    caller
}
