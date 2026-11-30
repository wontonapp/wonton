//! 各行为子模块共用的夹具：带房间的 Bot、调页面的参数、等确认卡片和开一轮链。

use super::*;
use crate::mcp::test_setup;

pub(in crate::mcp) struct Bot {
    pub(in crate::mcp) caller: Caller,
    pub(in crate::mcp) id: PluginId,
    pub(in crate::mcp) room: String,
}

impl Bot {
    /// 提供界面的插件。
    pub(in crate::mcp) fn plugin(&self) -> PluginId {
        PluginId::parse("app.example.notes").unwrap()
    }
}

pub(in crate::mcp) fn caller(plugin: &str) -> (Caller, PluginId) {
    let id = PluginId::parse(plugin).unwrap();
    let title = [("zh".to_owned(), "看板".to_owned())].into();
    (
        Caller::for_bot(
            id.clone(),
            Some(&title),
            "hermes".to_owned(),
            BotKeeper::User {
                username: "owner".into(),
            },
        ),
        id,
    )
}

pub(in crate::mcp) async fn register(bus: &Bus, plugin: &PluginId, room: &str) {
    let mut bots = bus.plugins.store().bots().load(plugin).unwrap();
    bots.bots.insert(
        "hermes".into(),
        BotEntry {
            account: crate::matrix::BotAccount {
                user_id: "@hermes:test".to_owned(),
                home_room: room.to_owned(),
            },
            device_id: None,
            keeper: BotKeeper::User {
                username: "owner".into(),
            },
            bus_token: "token".into(),
        },
    );
    bus.plugins.store().bots().save(plugin, &bots).unwrap();
}

pub(in crate::mcp) async fn attach_matrix(
    bus: &Bus,
    dir: &std::path::Path,
) -> crate::matrix::fake::Fake {
    let (fake, config) = crate::matrix::fake::start().await;
    let matrix = Matrix::connect(&config, dir, HttpClient::new())
        .await
        .unwrap();
    bus.attach_matrix(Some(std::sync::Arc::new(matrix)), "owner".into());
    fake
}

pub(in crate::mcp) async fn bot(
    plugin: &str,
) -> (test_setup::Setup, Bot, crate::matrix::fake::Fake) {
    let setup = setup_with_upstreams(Upstreams::new()).await;
    let (caller, id) = caller(plugin);
    let room = "!hermes:wonton.localhost";
    register(&setup.bus, &id, room).await;
    setup
        .bus
        .attach_agent_chains(AgentChains::for_test(setup.dir.path()).unwrap());
    let fake = attach_matrix(&setup.bus, &setup.dir.path().join("matrix")).await;
    fake.state().rooms.insert(
        room.to_owned(),
        crate::matrix::fake::Room {
            members: ["@hermes:test".to_owned(), "@owner:test".to_owned()]
                .into_iter()
                .collect(),
            invited: Default::default(),
            left: Default::default(),
            encrypted: true,
        },
    );
    let b = Bot {
        caller,
        id,
        room: room.to_owned(),
    };
    (setup, b, fake)
}

pub(in crate::mcp) fn pin_args(plugin: &str, path: &str, target: &str) -> Value {
    json!({"plugin": plugin, "path": path, "target": target})
}

pub(in crate::mcp) fn posted(s: &test_setup::Setup) -> usize {
    s.cards.posted.lock().unwrap().len()
}

pub(in crate::mcp) async fn wait_card(s: &test_setup::Setup) -> String {
    for _ in 0..500 {
        let (pending, _, _) = s.bus.confirmations().list(None);
        if let Some(card) = pending.first() {
            return card.id.clone();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("等了 5 秒还没有确认卡片");
}

pub(in crate::mcp) async fn wait_for_card(
    s: &test_setup::Setup,
    call: &mut tokio::task::JoinHandle<rmcp::model::CallToolResult>,
) -> String {
    for _ in 0..500 {
        if call.is_finished() {
            panic!("调用先结束了：{:?}", call.await);
        }
        let (pending, _, _) = s.bus.confirmations().list(None);
        if let Some(card) = pending.first() {
            return card.id.clone();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("等了 5 秒还没有确认卡片");
}

/// 这个 Bot 在它的房间开一轮，说话人是主人，返回链 ID。
pub(in crate::mcp) fn start_turn(s: &test_setup::Setup, b: &Bot, session: &str) -> String {
    s.bus
        .agent_chains()
        .unwrap()
        .ledger()
        .start_turn(
            BotRef {
                plugin_id: b.id.to_string(),
                bot: "hermes".into(),
            },
            ChainTurnReport::Start {
                session: session.into(),
                room: b.room.clone(),
                thread: None,
                sender: "@owner:wonton.localhost".into(),
                event_id: format!("${session}"),
            },
            None,
            "@owner:wonton.localhost".into(),
        )
        .unwrap()
        .chain
}
