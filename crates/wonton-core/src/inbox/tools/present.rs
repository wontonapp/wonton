//! `inbox_present`：把发送方的 `ui://` 资源读成页面卡片。

use rmcp::model::CallToolResult;
use serde_json::Value;
use wonton_protocol::inbox_request::InboxPresentRequest;
use wonton_protocol::inbox_validate::validate_network_domains;
use wonton_protocol::{INBOX_RESOURCE_SCHEME, InboxPayload, PagePayload};

use super::super::page;
use super::super::store::{CreateInput, Inbox, NewPage};
use super::common::{failure, finish, parse, recipient, sender};
use crate::mcp::{Bus, Caller, ToolFailure};

pub(super) async fn present(
    bus: &Bus,
    inbox: &std::sync::Arc<Inbox>,
    caller: &Caller,
    value: Value,
) -> Result<CallToolResult, ToolFailure> {
    let request: InboxPresentRequest = parse(value)?;
    let uri = request
        .resource_uri
        .as_deref()
        .ok_or_else(|| ToolFailure::new("invalid_input", "这个 PR 只收 resource_uri"))?;
    if !uri.starts_with(INBOX_RESOURCE_SCHEME) {
        return Err(ToolFailure::new("invalid_input", "资源要 ui:// 开头"));
    }
    validate_network_domains(&request.network_domains)
        .map_err(|e| ToolFailure::new("invalid_input", e.to_string()))?;
    let domains = request
        .network_domains
        .iter()
        .map(|d| wonton_protocol::normalize_network_domain(d).unwrap_or_else(|_| d.clone()))
        .collect::<Vec<_>>();
    let (html, mime) = fetch_resource(bus, caller, uri).await?;
    if !page::is_html(mime.as_deref()) {
        return Err(ToolFailure::new(
            "invalid_input",
            format!("资源 {uri} 不是 text/html"),
        ));
    }
    page::validate_size(html.len()).map_err(failure)?;
    let payload = PagePayload {
        resource_uri: Some(uri.to_owned()),
        file_id: None,
        caption: request.caption,
        network_domains: request.network_domains.clone(),
        actions: request.actions,
    };
    let created = inbox
        .create(CreateInput {
            kind: wonton_protocol::InboxType::Page,
            sender: sender(caller),
            recipient: recipient(bus, caller, request.audience)?,
            title: request.title.unwrap_or_else(|| payload.caption.clone()),
            body: String::new(),
            level: None,
            source: None,
            blocking: request.blocking,
            dedupe_key: request.dedupe_key,
            payload: InboxPayload::Page(payload),
            expires_in_ms: request.expires_in_ms,
            page: Some(NewPage {
                html,
                csp: page::policy(&domains),
            }),
        })
        .map_err(failure)?;
    finish(inbox, created, request.blocking).await
}

async fn fetch_resource(
    bus: &Bus,
    caller: &Caller,
    uri: &str,
) -> Result<(Vec<u8>, Option<String>), ToolFailure> {
    let Some(server) = bus
        .plugins()
        .mcp_servers()
        .into_iter()
        .find(|server| server.id == caller.id)
    else {
        return Err(ToolFailure::new(
            "service_unavailable",
            format!("{} 没有在运行的 MCP 服务", caller.id),
        ));
    };
    let result = bus
        .upstreams()
        .read_contents(&server, uri)
        .await
        .map_err(|e| ToolFailure::new("service_unavailable", e.to_string()))?;
    let Some(contents) = result.contents.into_iter().next() else {
        return Err(ToolFailure::new("invalid_input", "资源是空的"));
    };
    match contents {
        rmcp::model::ResourceContents::TextResourceContents {
            mime_type, text, ..
        } => Ok((text.into_bytes(), mime_type)),
        rmcp::model::ResourceContents::BlobResourceContents {
            mime_type, blob, ..
        } => {
            use base64::Engine;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(blob)
                .map_err(|e| {
                    ToolFailure::new("invalid_input", format!("资源不是合法 base64：{e}"))
                })?;
            Ok((bytes, mime_type))
        }
        other => Err(ToolFailure::new(
            "invalid_input",
            format!("读不懂的资源类型：{other:?}"),
        )),
    }
}
