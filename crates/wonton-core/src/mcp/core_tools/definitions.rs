use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde_json::{Value, json};

use super::super::{
    authoring_tools, file_tools, naming, panel_tools, people_tools, profile_tools, save_tools,
    send_message_tool,
};

pub(super) const LIST: &str = "list_plugins";
pub(in crate::mcp) const SEARCH: &str = "search_catalog";
pub(super) const INSTALL: &str = "install_plugin";
pub(super) const UNINSTALL: &str = "uninstall_plugin";
pub(super) const SET_PERMISSION: &str = "set_plugin_permission";
pub(in crate::mcp) const HELP: &str = "help";
pub(super) const SEND_MESSAGE: &str = send_message_tool::SEND_MESSAGE;

fn schema(value: Value) -> Arc<JsonObject> {
    match value {
        Value::Object(map) => Arc::new(map),
        _ => unreachable!("工具的参数表是 JSON 对象"),
    }
}

pub(in crate::mcp) fn tool(name: &str, description: &str, input: Value, read_only: bool) -> Tool {
    Tool::new(
        naming::join(naming::CORE, name),
        description.to_owned(),
        schema(input),
    )
    .with_annotations(
        ToolAnnotations::new()
            .read_only(read_only)
            .destructive(name == UNINSTALL)
            .open_world(false),
    )
}

pub fn definitions() -> Vec<Tool> {
    let id = json!({"type": "string", "description": "插件 ID，如 app.example.files"});
    let dir_param =
        json!({"type": "string", "description": "outbox 里的相对路径，如 myapp；装的是你写的插件"});
    let mut tools = vec![
        tool(
            LIST,
            "列出家里服务器上已经装的插件：ID、名字、版本、状态和网页地址。",
            json!({"type": "object", "properties": {}}),
            true,
        ),
        tool(
            SEARCH,
            "在官方索引里按关键词找可以安装的插件：ID、名字、说明和要申请的权限。不写关键词时列出全部。",
            json!({"type": "object", "properties": {
                "query": {"type": "string", "description": "关键词，多个用空格分开"},
            }}),
            true,
        ),
        tool(
            INSTALL,
            "安装一个插件。`id` 是官方索引里的插件；`dir` 是你自己写的、放在 outbox 里的插件目录\
             （先用 wonton__plugin_guide 读说明、wonton__check_plugin 校验到没有 problems）。两种安装都要主人确认：\
             调用前告诉主人的是“我会发起安装，确认卡片会发到 Wonton App 里的“Wonton”私聊”，主人点了允许才会装。\
             调用会一直等到主人回答或者确认过期（10 分钟）。装没装上以这条调用返回的结果为准：说失败就是没装上，\
             把原因和下一步照实转告；等结果的期间主人问起来，说正在等确认。",
            json!({"type": "object", "properties": {"id": id, "dir": dir_param}, "required": []}),
            false,
        ),
        tool(
            UNINSTALL,
            "卸载一个已经装的插件。调用前先告诉主人你会发起卸载，确认卡片会发到 Wonton App 里的“Wonton”私聊。\
             调用会一直等到主人回答或者确认过期（10 分钟）；卸没卸掉以返回的结果为准，照实转告。",
            json!({"type": "object", "properties": {
                "id": id,
                "delete_data": {"type": "boolean", "description": "同时删除它的数据，不可恢复；默认保留"},
            }, "required": ["id"]}),
            false,
        ),
    ];
    tools.push(tool(
        SET_PERMISSION,
        "打开或关掉一个插件的可选权限（如 docker.socket）。每次都要按归属人的装卸权限确认。调用前先告诉使用者会发起这项改动，改没改成以返回的结果为准。",
        json!({"type": "object", "properties": {
            "id": id,
            "permission": {"type": "string", "description": "权限写法，如 docker.socket"},
            "enabled": {"type": "boolean", "description": "true 打开，false 关掉"},
        }, "required": ["id", "permission", "enabled"]}),
        false,
    ));
    tools.push(tool(
        HELP,
        "查 Wonton 和 Wonton App 的帮助文档：怎么加设备、接模型、装应用、用底栏和确认卡片、升级、备份、连不上怎么办。\
         主人问到这些时先查这里再回答，不要凭印象说。不写 topic 时返回目录，写了返回那一页。",
        json!({"type": "object", "properties": {
            "topic": {"type": "string", "description": "目录里的主题，如 devices"},
            "lang": {"type": "string", "description": "语言，如 zh、en；不写时用 App 的语言"},
        }}),
        true,
    ));
    tools.extend(file_tools::definitions());
    tools.extend(save_tools::definitions());
    tools.extend(authoring_tools::definitions());
    tools.extend(profile_tools::definitions());
    tools.extend(people_tools::definitions());
    tools.extend(panel_tools::definitions());
    tools.extend(crate::inbox::definitions());
    tools.push(send_message_tool::definition());
    tools
}
