//! 插件列表里的视图：插件表现在是什么样，App 看到的就是什么。

use serde::Serialize;

use super::super::entry::Entry;
use super::super::entry::Health;
use super::super::entry::PluginStatus;
use super::super::manifest::{LocalizedText, PluginId};

use super::PluginManager;

#[derive(Debug, Clone, Serialize)]
pub struct PluginView {
    pub id: PluginId,
    pub version: String,
    pub title: LocalizedText,
    pub status: PluginStatus,
    /// 只有运行中的插件才有。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<Health>,
    pub url: Option<String>,
}

impl PluginManager {
    pub(in crate::plugin) fn view(&self, id: &PluginId, entry: &Entry) -> PluginView {
        PluginView {
            id: id.clone(),
            version: entry.version.clone(),
            title: entry.title.clone(),
            // 托管插件刚装上时提供方的状态在插件表里，调用方可能正拿着写锁：这里给记录里的状态，列表和网关现看。
            status: entry.status.clone(),
            health: entry.health,
            url: self.open_url(id, entry),
        }
    }

    /// 插件网页的 origin；用户打开的地址还要加清单声明的入口路径（见 [`Self::open_url`]）。
    pub(in crate::plugin) fn web_url(&self, id: &PluginId) -> String {
        self.cfg
            .public
            .origin(&self.cfg.public.plugin_host(&id.slug()))
    }

    /// 用户打开的插件网页地址：origin 加清单声明的入口路径（核心原样拼接，不再编码）。
    /// 网关按 Host 转发，代理路由不含入口路径；入口路径只决定打开时落在哪一页。
    pub(in crate::plugin) fn open_url(&self, id: &PluginId, entry: &Entry) -> Option<String> {
        entry
            .has_webui
            .then(|| format!("{}{}", self.web_url(id), entry.entry_path()))
    }
}
