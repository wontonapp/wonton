//! 可更新的应用和商店查找。

use wonton_protocol::{InstalledPlugin, PluginState, PluginsViewModel, StoreItem, UpdatablePlugin};

/// 有新版本可升级的应用：核心查到新版本的，加上商店里版本号和装着的不一样的；正在装、升、卸的不算。
pub(in crate::plugins) fn updatable(view: &PluginsViewModel) -> Vec<UpdatablePlugin> {
    let installed = view.installed.iter().flat_map(|list| &list.plugins);
    installed
        .filter(|plugin| plugin.install_failure.is_none() && !is_busy(plugin))
        .filter_map(|plugin| {
            if let Some(offer) = &plugin.upgrade {
                return Some(updatable_of(plugin, &offer.version));
            }
            // 主人上传的包没有来源，核心升不了它：升级接口对没有 origin 的记录直接报 not_found。
            // 商店里版本号不一样也不算可更新，不然“全部更新”答应了核心做不到的事。预装插件也没有来源，
            // 但核心查到报价时走上面的分支，照样算，行尾的“更新”也不藏。
            plugin.source.as_ref()?;
            let item = store_item(view, &plugin.id)?;
            // 升级检查还没跑到时，商店里版本号和装着的不一样的也算（和行尾“更新”按钮同一个口径）。
            (item.installed_version.as_deref() != Some(item.version.as_str()))
                .then(|| updatable_of(plugin, &item.version))
        })
        .collect()
}

fn updatable_of(plugin: &InstalledPlugin, version: &str) -> UpdatablePlugin {
    UpdatablePlugin {
        plugin_id: plugin.id.clone(),
        title: plugin.title.clone(),
        version: version.to_owned(),
        icon: plugin.icon.clone(),
    }
}

/// “我的应用”之外还有能加的应用：小标题旁的“全部”和最后一行都进“全部应用”。
/// 点了一行“我的应用”打开什么：和 Bot 的私聊在前，插件网页在后；两个都没有的点不开，不进侧边栏。
fn is_busy(plugin: &InstalledPlugin) -> bool {
    matches!(
        plugin.status,
        PluginState::Installing | PluginState::Upgrading | PluginState::Uninstalling
    )
}

pub(super) fn store_items(view: &PluginsViewModel) -> impl Iterator<Item = &StoreItem> {
    let official = view.store.iter().flat_map(|store| &store.official.plugins);
    let added = view
        .store
        .iter()
        .flat_map(|store| &store.added)
        .flat_map(|source| &source.section.plugins);
    let community = view.store.iter().flat_map(|store| &store.community.plugins);
    official.chain(added).chain(community)
}

pub(super) fn store_item<'a>(view: &'a PluginsViewModel, id: &str) -> Option<&'a StoreItem> {
    store_items(view).find(|item| item.id == id)
}
