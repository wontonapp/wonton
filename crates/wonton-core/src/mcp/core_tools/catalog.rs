use rmcp::model::JsonObject;
use serde_json::{Value, json};

use super::super::cards;
use super::super::{Bus, ToolFailure};
use crate::plugin::manifest::Manifest;
use crate::plugin::storefront::index::Listed;

/// 官方索引里 Bot 能看到的插件，和读索引时遇到的问题。一个都读不到又有问题时报错，免得 Bot 以为索引是空的。
pub(super) async fn official(bus: &Bus) -> Result<(Vec<Listed>, Option<String>), ToolFailure> {
    let (index, problem) = bus.plugins.official_index().await;
    let problem = problem.map(|p| p.details);
    let listed = index.plugins;
    match problem {
        Some(problem) if listed.is_empty() => Err(ToolFailure::new(
            "source_unavailable",
            format!("官方索引用不了：{problem}"),
        )),
        problem => Ok((listed, problem)),
    }
}

pub(super) async fn search(bus: &Bus, args: &JsonObject) -> Result<Value, ToolFailure> {
    let words: Vec<String> = args
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let (listed, problem) = official(bus).await?;
    // 权限的说明按主人的语言写：这个工具是 Agent 替主人调的，请求里没有 Accept-Language。
    let langs = bus.plugins.owner_languages();
    let found: Vec<Value> = listed
        .iter()
        .map(|l| &l.manifest)
        .filter(|m| {
            let text = searchable(m);
            words.iter().all(|word| text.contains(word))
        })
        .map(|m| {
            json!({
                "id": m.id,
                "title": cards::text(&m.title),
                "description": cards::text(&m.description),
                "version": m.version,
                "permissions": m
                    .permissions
                    .iter()
                    .map(|p| cards::permission(p, &langs))
                    .collect::<Vec<_>>(),
                "installed": bus.plugins.is_installed(&m.id),
            })
        })
        .collect();
    let mut result = json!({ "plugins": found });
    if let Some(problem) = problem {
        result["problem"] = json!(problem);
    }
    Ok(result)
}

/// 每个词都出现在 ID、名字或说明里才算找到（不分大小写）。
fn searchable(manifest: &Manifest) -> String {
    let texts = [&manifest.title, &manifest.description];
    let mut text = manifest.id.to_string();
    for value in texts.iter().flat_map(|t| t.values()) {
        text.push(' ');
        text.push_str(value);
    }
    text.to_lowercase()
}
