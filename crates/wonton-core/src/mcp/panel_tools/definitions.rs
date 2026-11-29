use std::sync::Arc;

use rmcp::model::{JsonObject, Tool};
use serde_json::{Value, json};

use super::super::naming;

pub const PIN: &str = "pin_page";
pub const UNPIN: &str = "unpin_page";
pub const LIST: &str = "list_pinned_pages";

fn schema(value: Value) -> Arc<JsonObject> {
    match value {
        Value::Object(map) => Arc::new(map),
        _ => unreachable!("工具的参数表是 JSON 对象"),
    }
}

fn tool(name: &str, description: &str, input: Value, read_only: bool) -> Tool {
    Tool::new(
        naming::join(naming::CORE, name),
        description.to_owned(),
        schema(input),
    )
    .with_annotations(
        rmcp::model::ToolAnnotations::new()
            .read_only(read_only)
            .destructive(name == UNPIN)
            .open_world(name == PIN),
    )
}

pub fn definitions() -> Vec<Tool> {
    let target = json!({
        "type": "string",
        "enum": ["room", "main"],
        "description": "钉到哪：room 是你自己的房间（默认），main 是主人的主聊天页面板",
    });
    let page = json!({"type": "object", "properties": {
        "plugin": {"type": "string", "description": "插件 ID；配 path 或 resource_uri 用"},
        "path": {"type": "string", "description": "插件网站里的路径，如 /reports/today；只留在这个插件网站里"},
        "url": {"type": "string", "description": "公网网页，只收 https://"},
        "resource_uri": {"type": "string", "description": "MCP Apps 的 ui:// 资源；要同时给提供它的 plugin"},
        "title": {"type": "string", "description": "页面的名字；不写按页面补"},
        "target": target.clone(),
        "attention": {"type": "boolean", "description": "画红点提醒主人看；默认不画"},
    }, "required": []});
    vec![
        tool(
            PIN,
            "把一个页面钉到面板上：你自己房间的面板（默认），或主人的主聊天页面板。页面是已装插件里的一页\
             （plugin 加 path）、公网网页（url），或插件提供的 MCP Apps 界面（plugin 加 resource_uri）。\
             同一个页面再钉一次是更新名字和红点。钉进自己的房间不问；第一次钉进主面板会在你的房间里发确认\
             卡片，调用等到主人回答。面板满了（5 页）会如实返回放不下。",
            page,
            false,
        ),
        tool(
            UNPIN,
            "把你自己钉过的一个页面从面板上拿掉。参数和钉的时候一样（页面加 target）。",
            json!({"type": "object", "properties": {
                "plugin": {"type": "string"},
                "path": {"type": "string"},
                "url": {"type": "string"},
                "resource_uri": {"type": "string"},
                "target": target,
            }, "required": []}),
            false,
        ),
        tool(
            LIST,
            "列出你自己钉在面板上的页面和钉到哪，以及主人有没有同意你往主面板钉页。",
            json!({"type": "object", "properties": {}}),
            true,
        ),
    ]
}
