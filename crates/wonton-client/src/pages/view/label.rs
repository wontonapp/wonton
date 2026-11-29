//! 页面标题。

use wonton_protocol::TabRef;

use super::super::StoredItem;

/// 插件里的某一页没起名字时，拿路径的末段当标题。
pub(crate) fn path_title(path: &str) -> String {
    path.split(['?', '#'])
        .next()
        .unwrap_or(path)
        .rsplit('/')
        .find(|segment| !segment.is_empty())
        .unwrap_or(path)
        .to_owned()
}

pub(crate) fn item_title(item: &StoredItem) -> String {
    if let TabRef::Bot { bot, .. } = &item.tab {
        return item
            .page
            .as_ref()
            .map(|page| page.plugin_title.clone())
            .unwrap_or_else(|| bot.bot.clone());
    }
    item.page
        .as_ref()
        .expect("plugin tab item must keep its page metadata")
        .plugin_title
        .clone()
}
