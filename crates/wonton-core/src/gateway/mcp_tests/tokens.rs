//! 总线令牌认 Bot，以及核心给插件带的 `_meta`。

use hyper::StatusCode;
use rmcp::ClientLifecycleMode;
use rmcp::model::{CallToolRequestParams, ClientConfig, MetaObject, RequestMetaObject};
use rmcp::service::{RoleClient, RunningService};
use serde_json::{Value, json};
use wonton_protocol::BotKeeper;

use super::{Home, start, text};
use crate::members::MemberRecord;
use crate::plugin::{Permission, PluginId};

/// 装好总线家人记录和三个 Bot 令牌的网关：alice 的私人 Bot（admin 角色）、family 共享 Bot，
/// 以及别的插件 Bob 的令牌。
async fn bus_home_with_bot_records() -> Home {
    let home = start(Some(vec![Permission::Tools])).await;
    let agent_id = PluginId::parse("com.example.agent").unwrap();
    let other_id = PluginId::parse("com.example.other").unwrap();
    home.members
        .invite(MemberRecord {
            invited_by: None,
            role_id: "admin".into(),
            ..crate::members::MemberRecord::for_test("alice")
        })
        .unwrap();
    home.gateway.mcp.as_ref().unwrap().bus.attach_people(
        "test".into(),
        home.members.clone(),
        home.gateway.roles.clone(),
    );
    home.manager.bot_records_for_test(
        &agent_id,
        &[
            (
                "alice",
                "@agent-alice:test",
                BotKeeper::User {
                    username: "alice".to_owned(),
                },
                "token-alice",
            ),
            (
                "family",
                "@agent-family:test",
                BotKeeper::Household,
                "token-family",
            ),
        ],
    );
    home.manager.bot_records_for_test(
        &other_id,
        &[(
            "bob",
            "@other-bob:test",
            BotKeeper::User {
                username: "owner".to_owned(),
            },
            "token-bob",
        )],
    );
    home
}

async fn agent_at_token(home: &Home, token: &str) -> RunningService<RoleClient, ClientConfig> {
    home.agent_at(
        format!("{}/token-{token}", home.mcp_url()),
        ClientLifecycleMode::Auto {
            preferred_versions: vec![rmcp::model::ProtocolVersion::V_2026_07_28],
            legacy_version: Some(rmcp::model::ProtocolVersion::V_2025_11_25),
        },
    )
    .await
}

async fn call_search(service: &RunningService<RoleClient, ClientConfig>, name: &str) {
    let request = CallToolRequestParams::new("app-example-notes__search")
        .with_arguments(json!({"name": name}).as_object().cloned().unwrap());
    let result = service.peer().call_tool(request).await.unwrap();
    assert_eq!(text(&result), format!("找到 {name}.txt"));
}

/// 私人 Bot 的 `_meta` 带归属人和他的能力；共享 Bot 两个都不带（ADR-0088 第 8 节）。
#[tokio::test]
async fn bus_meta_carries_the_keeper_identity_and_capabilities() {
    let home = bus_home_with_bot_records().await;

    // 私人 Bot：`_meta` 带上归属人的用户名和能力。
    let alice = agent_at_token(&home, "alice").await;
    call_search(&alice, "x").await;
    let metas = home.notes.received_meta.lock().unwrap().clone();
    let last = metas.last().unwrap().as_ref().expect("调用带 _meta");
    assert_eq!(
        last.get(wonton_protocol::TOOL_CALL_USER_META)
            .and_then(|v| v.as_str()),
        Some("alice")
    );
    assert_eq!(
        last.get(wonton_protocol::TOOL_CALL_CAPABILITIES_META),
        Some(&json!(["plugin_admin"])),
        "admin 角色的归属人带插件管理员能力"
    );

    // 共享 Bot：不带人也不带能力（核心不知道是谁让它办事的）。
    let family = agent_at_token(&home, "family").await;
    call_search(&family, "y").await;
    let metas = home.notes.received_meta.lock().unwrap().clone();
    let last = metas.last().unwrap().as_ref().expect("调用送达插件");
    assert!(
        !last.contains_key(wonton_protocol::TOOL_CALL_USER_META),
        "共享 Bot 不带用户：{last:?}"
    );
    assert!(
        !last.contains_key(wonton_protocol::TOOL_CALL_CAPABILITIES_META),
        "共享 Bot 不带能力：{last:?}"
    );
}

/// ADR-0114 卡 0 实验（rmcp 会不会丢 `_meta`）：插件工具的 `_meta` 经核心到 Agent 原样保留；
/// 核心自己往 `tools/call` 的 `_meta` 里写的身份键也能到插件，调用方自己塞的键到不了。
/// 结论回写 ADR 待验证第 4 条；`app.wonton/card`、`app.wonton/files` 走 tools/list 可行。
#[tokio::test]
async fn tool_meta_survives_the_bus_and_core_call_meta_reaches_the_plugin() {
    let home = bus_home_with_bot_records().await;
    let alice = agent_at_token(&home, "alice").await;
    let listed = alice.peer().list_tools(None).await.unwrap();
    let search = listed
        .tools
        .iter()
        .find(|tool| tool.name == "app-example-notes__search")
        .unwrap_or_else(|| {
            panic!(
                "工具: {:?}",
                listed.tools.iter().map(|t| &t.name).collect::<Vec<_>>()
            )
        });
    println!("Agent 看到的工具 _meta: {:?}", search.meta);
    let meta = search.meta.as_ref().expect("工具 _meta 应到 Agent");
    assert_eq!(meta.0.get("app.wonton/card"), Some(&json!({"title": "T"})));
    assert_eq!(meta.0.get("app.wonton/files"), Some(&json!(["photo"])));

    // 核心自己写进 `_meta` 的身份键到得了插件；调用方自己塞的 `app.wonton/card` 现在会被核心丢掉。
    let mut params = CallToolRequestParams::new("app-example-notes__search")
        .with_arguments(json!({"name": "x"}).as_object().cloned().unwrap());
    params.meta = Some(RequestMetaObject(MetaObject(
        json!({"app.wonton/card": {"title": "T"}})
            .as_object()
            .cloned()
            .unwrap(),
    )));
    alice.peer().call_tool(params).await.unwrap();
    let metas = home.notes.received_meta.lock().unwrap().clone();
    let last = metas.last().expect("调用送达插件").as_ref().unwrap();
    println!("插件收到的 _meta 键: {:?}", last.keys().collect::<Vec<_>>());
    assert_eq!(
        last.get(wonton_protocol::TOOL_CALL_USER_META)
            .and_then(Value::as_str),
        Some("alice"),
        "核心写的身份 _meta 应到插件"
    );
    assert!(
        !last.contains_key("app.wonton/card"),
        "调用方自己塞的 _meta 现在到不了插件：{last:?}"
    );
}

/// 总线令牌认得出 Bot，别的插件、无令牌和编造的令牌都 403。
#[tokio::test]
async fn bus_tokens_reject_foreign_or_missing_ones() {
    let home = bus_home_with_bot_records().await;

    // 别的插件的总线令牌：403。
    let (status, _) = home.raw_get(&format!("{}/token-bob", home.mcp_url())).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "别的插件的令牌不该被认");

    // 有 Bot 记录的插件不带令牌：拒绝。
    let (status, _) = home.raw_get(&home.mcp_url()).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "Agent 的插件要用带令牌的地址"
    );

    // 不存在的令牌：403。
    let (status, _) = home.raw_get(&format!("{}/nope", home.mcp_url())).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
