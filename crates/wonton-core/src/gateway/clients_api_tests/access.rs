//! 主人令牌、`x-wonton-clients` 头和 MCP 工具暴露。

use super::*;

#[tokio::test]
async fn family_member_forbidden() {
    let h = Harness::start(None).await;
    h.members
        .invite(MemberRecord {
            invited_by: None,
            username: "mia".into(),
            user_id: "@mia:test".into(),
            display_name: "Mia".into(),
            email: None,
            role_id: crate::roles::DEFAULT_INVITE_ROLE.to_owned(),
            status: wonton_protocol::MemberStatus::Joined,
            wants_private_bot: false,
            private_bot: None,
            pairing_code_hash: None,
            pairing_code_expires_at_ms: None,
        })
        .unwrap();
    let device = iroh::SecretKey::generate().public();
    h.tunnel
        .devices
        .add_if(device, None, Some("mia".into()), |_| true)
        .unwrap();
    for (method, path, body) in [
        (Method::GET, wonton_protocol::clients_path(), ""),
        (
            Method::PUT,
            format!(
                "{}/io.wonton.test.client/entries/public",
                wonton_protocol::clients_path()
            ),
            "{\"enabled\":true}",
        ),
    ] {
        let reply = send_as(
            &h.app,
            Some(device),
            method,
            CORE,
            &path,
            &[
                ("x-wonton-clients", "1"),
                ("content-type", "application/json"),
            ],
            body,
        )
        .await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.text());
        assert!(reply.headers.get("access-control-allow-origin").is_none());
    }
}

#[tokio::test]
async fn missing_clients_header_rejected() {
    let h = Harness::start(None).await;
    let bearer = format!("Bearer {TOKEN}");
    for (method, path, body) in [
        (Method::GET, wonton_protocol::clients_path(), ""),
        (
            Method::PUT,
            format!(
                "{}/io.wonton.test.client/entries/lan",
                wonton_protocol::clients_path()
            ),
            "{\"enabled\":true}",
        ),
    ] {
        let reply = send_as(
            &h.app,
            None,
            method,
            CORE,
            &path,
            &[
                ("authorization", &bearer),
                ("content-type", "application/json"),
            ],
            body,
        )
        .await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{}", reply.text());
        assert!(reply.headers.get("access-control-allow-origin").is_none());
    }
}

#[tokio::test]
async fn no_mcp_tool_for_switches() {
    let home = crate::gateway::mcp_tests::start(Some(vec![crate::plugin::Permission::Tools])).await;
    let agent = home.agent().await;
    let tools = agent.peer().list_all_tools().await.unwrap();
    for tool in tools {
        let name = tool.name.as_ref();
        assert!(
            !name.starts_with("wonton__") || (!name.contains("clients") && !name.contains("entry")),
            "{name}"
        );
    }
}
