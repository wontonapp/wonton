use rmcp::model::ResourceContents;
use serde_json::Value;

/// 界面资源最多这么大：面板不是拿它传大文件的。
pub(crate) const MAX_RESOURCE: usize = 8 << 20;

/// 界面从资源内容里带的 `_meta.ui.csp`。
pub(crate) fn resource_csp(contents: &[ResourceContents]) -> Option<&Value> {
    let meta = match contents.first()? {
        ResourceContents::TextResourceContents { meta, .. }
        | ResourceContents::BlobResourceContents { meta, .. } => meta.as_ref()?,
        _ => return None,
    };
    meta.0.get("ui")?.get("csp")
}

pub(crate) fn html(contents: &[ResourceContents]) -> Result<String, String> {
    let Some(first) = contents.first() else {
        return Err("资源是空的".to_owned());
    };
    match first {
        ResourceContents::TextResourceContents {
            text, mime_type, ..
        } => {
            if !mime_type
                .as_deref()
                .is_some_and(|mime| mime.starts_with("text/html"))
            {
                return Err(format!(
                    "资源不是 HTML（{}）",
                    mime_type.as_deref().unwrap_or("没有类型")
                ));
            }
            if text.len() > MAX_RESOURCE {
                return Err("资源超过上限".to_owned());
            }
            Ok(text.clone())
        }
        _ => Err("资源不是文本".to_owned()),
    }
}
