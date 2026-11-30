//! 工具清单与参数的 JSON Schema。

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde_json::{Value, json};
use wonton_protocol::{
    INBOX_ASK_TOOL, INBOX_CANCEL_TOOL, INBOX_CONFIRM_TOOL, INBOX_NOTICE_TOOL, INBOX_PRESENT_TOOL,
    INBOX_RECAP_TOOL, INBOX_UPDATE_TOOL, INBOX_WAIT_TOOL,
};

fn tool(name: &str, description: &str, input: Value) -> Tool {
    Tool::new(name.to_owned(), description.to_owned(), schema(input)).with_annotations(
        ToolAnnotations::new()
            .read_only(false)
            .destructive(false)
            .open_world(false),
    )
}

fn schema(value: Value) -> std::sync::Arc<JsonObject> {
    match value {
        Value::Object(map) => std::sync::Arc::new(map),
        _ => unreachable!("工具参数是 JSON 对象"),
    }
}

pub(crate) fn definitions() -> Vec<Tool> {
    vec![
        tool(
            INBOX_ASK_TOOL,
            "给主人发一张问题卡，答案按题目结构化回来。1–4 题、每题 2–4 个选项（或 0 个自由回答），\
             永远有“其他”。阻塞时一直等到主人回答或过期；异步时立刻返回 item_id，之后用 wonton__inbox_wait 等。\
             一件事一张卡，简单的事在聊天里问。",
            json!({"type": "object", "properties": {
                "title": {"type": "string"},
                "questions": {"type": "array", "items": {"type": "object"}},
                "blocking": {"type": "boolean", "default": true},
                "expires_in_ms": {"type": "integer"},
                "dedupe_key": {"type": "string"},
                "audience": {"type": "string", "enum": ["keeper", "admins"]}
            }, "required": ["questions"]}),
        ),
        tool(
            INBOX_PRESENT_TOOL,
            "把发送方自己的一个 `ui://` MCP 资源读成快照，作为可翻看的页面卡片发进收件箱。页面默认断网；\
             要联网就在 network_domains 里列域名（https:// 或 wss://），卡上会写“会访问”。",
            json!({"type": "object", "properties": {
                "title": {"type": "string"},
                "resource_uri": {"type": "string"},
                "caption": {"type": "string"},
                "network_domains": {"type": "array", "items": {"type": "string"}},
                "actions": {"type": "array", "items": {"type": "object"}},
                "blocking": {"type": "boolean", "default": false},
                "expires_in_ms": {"type": "integer"},
                "dedupe_key": {"type": "string"},
                "audience": {"type": "string", "enum": ["keeper", "admins"]}
            }, "required": ["resource_uri", "caption"]}),
        ),
        tool(
            INBOX_RECAP_TOOL,
            "发一条两三句的收尾：现在是什么状态、还缺什么，至多一个问题、1–2 个按钮。",
            json!({"type": "object", "properties": {
                "summary": {"type": "string"},
                "question": {"type": "string"},
                "actions": {"type": "array", "items": {"type": "object"}},
                "blocking": {"type": "boolean", "default": false},
                "expires_in_ms": {"type": "integer"},
                "dedupe_key": {"type": "string"},
                "audience": {"type": "string", "enum": ["keeper", "admins"]}
            }, "required": ["summary"]}),
        ),
        tool(
            INBOX_CONFIRM_TOOL,
            "发一张固定确认：允许/拒绝（发送方支持时加本会话/总是）。高风险操作把原始命令放进 detail，默认折叠。",
            json!({"type": "object", "properties": {
                "title": {"type": "string"},
                "body": {"type": "string"},
                "detail": {"type": "string"},
                "risk": {"type": "string", "enum": ["high", "very_high", "highest"]},
                "choices": {"type": "array", "items": {"type": "object"}},
                "expires_in_ms": {"type": "integer"},
                "dedupe_key": {"type": "string"},
                "audience": {"type": "string", "enum": ["keeper", "admins"]}
            }, "required": ["title", "body"]}),
        ),
        tool(
            INBOX_NOTICE_TOOL,
            "发一条只读通知，不进角标。只是告知用 notice；要人拍板用 ask/confirm。",
            json!({"type": "object", "properties": {
                "title": {"type": "string"},
                "body": {"type": "string"},
                "level": {"type": "string", "enum": ["info", "warning", "critical"]},
                "link": {"type": "string"},
                "action": {"type": "object"},
                "dedupe_key": {"type": "string"},
                "audience": {"type": "string", "enum": ["keeper", "admins"]}
            }, "required": ["title", "body", "level"]}),
        ),
        tool(
            INBOX_WAIT_TOOL,
            "等一条条目的答案或状态变化；不写 after_revision 就看当前。异步条目建了之后用它等结果。",
            json!({"type": "object", "properties": {
                "item_id": {"type": "string"},
                "after_revision": {"type": "integer"}
            }, "required": ["item_id"]}),
        ),
        tool(
            INBOX_CANCEL_TOOL,
            "发送方撤回一条还没答的条目；阻塞着的调用方会拿到“已撤回”。",
            json!({"type": "object", "properties": {
                "item_id": {"type": "string"},
                "reason": {"type": "string"}
            }, "required": ["item_id"]}),
        ),
        tool(
            INBOX_UPDATE_TOOL,
            "更新一条还没答的条目的摘要/进度（长任务），不新建、不刷屏。",
            json!({"type": "object", "properties": {
                "item_id": {"type": "string"},
                "summary": {"type": "string"},
                "progress": {"type": "number"}
            }, "required": ["item_id"]}),
        ),
    ]
}
