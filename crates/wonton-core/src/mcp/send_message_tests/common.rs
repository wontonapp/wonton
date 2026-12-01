//! 各行为子模块共用的夹具：带 Bot 的 Setup、成员、卡片结果读取和开一轮链。

use super::*;

pub(in crate::mcp) const ID: &str = "com.example.agent";
pub(in crate::mcp) const TOOL: &str = "wonton__send_message";

pub(in crate::mcp) struct Send {
    pub(in crate::mcp) s: Setup,
    pub(in crate::mcp) caller: Caller,
    pub(in crate::mcp) chains: Arc<AgentChains>,
}

pub(in crate::mcp) async fn send_setup() -> Send {
    let s = test_setup::setup_optional().await;
    let id = PluginId::parse(ID).unwrap();
    s.manager.bot_records_for_test(
        &id,
        &[(
            "main",
            "@bot:example.com",
            BotKeeper::User {
                username: "owner".into(),
            },
            "token",
        )],
    );
    let caller = Caller::for_bot(
        id,
        None,
        "main".into(),
        BotKeeper::User {
            username: "owner".into(),
        },
    );
    s.bus.attach_friends(Arc::new(
        crate::friends::Friends::open(s.dir.path().join("friends")).unwrap(),
    ));
    let chains = AgentChains::for_test(s.dir.path()).unwrap();
    s.bus.attach_agent_chains(chains.clone());
    Send { s, caller, chains }
}

pub(in crate::mcp) fn member(username: &str, display: &str) -> MemberRecord {
    MemberRecord {
        invited_by: None,
        display_name: display.into(),
        ..MemberRecord::for_test(username)
    }
}

pub(in crate::mcp) fn failure_kind(result: &rmcp::model::CallToolResult) -> Option<String> {
    result
        .meta
        .as_ref()?
        .0
        .get("app.wonton/failure")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

pub(in crate::mcp) fn confirmation_of(result: &rmcp::model::CallToolResult) -> Option<String> {
    result
        .meta
        .as_ref()?
        .0
        .get("app.wonton/confirmation")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

pub(in crate::mcp) fn failed(result: &rmcp::model::CallToolResult) -> bool {
    result.is_error.unwrap_or(false)
}

pub(in crate::mcp) fn bot_ref() -> BotRef {
    BotRef {
        plugin_id: ID.into(),
        bot: "main".into(),
    }
}

pub(in crate::mcp) fn chain_caller(send: &Send, session: &str, sender: &str) -> Caller {
    let mut caller = send.caller.clone();
    caller.sender = Some(
        match sender
            .strip_prefix('@')
            .and_then(|rest| rest.split_once(':'))
        {
            Some((_, server)) if server == send.s.bus.people().unwrap().server_name.as_str() => {
                TurnSender::Local(sender.into())
            }
            _ => TurnSender::Unknown,
        },
    );
    let grant = send
        .chains
        .ledger()
        .start_turn(
            bot_ref(),
            ChainTurnReport::Start {
                session: session.into(),
                room: "!room:wonton.localhost".into(),
                thread: None,
                sender: sender.into(),
                event_id: format!("${session}"),
            },
            // 说话人不是 Bot：链代表就是说话人。
            None,
            sender.into(),
        )
        .unwrap();
    caller.chain = Some(grant.chain);
    caller
}

/// 按调用头里的会话找这一轮的链，和网关进来时做的一样。
pub(in crate::mcp) fn session_header_chain(
    send: &Send,
    caller: &Caller,
    session: &str,
) -> (String, String) {
    let mut headers = hyper::HeaderMap::new();
    headers.insert(wonton_protocol::SESSION_HEADER, session.parse().unwrap());
    super::server::chain_session(&send.s.bus, caller, Some(&headers))
        .expect("调用头里的会话认得出来")
}
