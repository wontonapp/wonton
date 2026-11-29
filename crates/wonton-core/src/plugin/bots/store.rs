//! Bot 记录和它在磁盘上的文件：读、写、删，以及扫全部记录。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wonton_protocol::BotKeeper;

use super::super::manifest::PluginId;
use super::super::store::{StoreError, create_private_dir, read_json, remove_file, write_json};
use crate::matrix::BotAccount;

/// 一个 Bot 的记录：Matrix 身份、正在用的设备、归属人和总线令牌。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotEntry {
    #[serde(flatten)]
    pub account: BotAccount,
    /// 插件容器正在用的设备；卸载或安装失败回滚后为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    pub keeper: BotKeeper,
    /// 总线令牌，在 `WONTON_MCP_URL` 的路径里（`/mcp/<令牌>`）。建 Bot 时生成，之后不变。
    pub bus_token: String,
}

/// 一个插件的全部 Bot 记录，每个插件一个 JSON 文件（0600）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginBots {
    #[serde(default)]
    pub bots: BTreeMap<String, BotEntry>,
}

/// Bot 记录的存取。
pub struct BotStore {
    pub(in crate::plugin) dir: PathBuf,
}

impl BotStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, id: &PluginId) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    pub fn load(&self, id: &PluginId) -> Result<PluginBots, StoreError> {
        Ok(read_json::<PluginBots>(&self.path(id))?.unwrap_or_default())
    }

    /// 一个 Bot 的记录。
    pub fn entry(&self, id: &PluginId, bot: &str) -> Result<Option<BotEntry>, StoreError> {
        Ok(self.load(id)?.bots.get(bot).cloned())
    }

    pub fn save(&self, id: &PluginId, bots: &PluginBots) -> Result<(), StoreError> {
        create_private_dir(&self.dir)?;
        write_json(&self.path(id), bots)
    }

    pub fn remove(&self, id: &PluginId) -> Result<(), StoreError> {
        remove_file(&self.path(id))
    }

    /// 全部 Bot 用掉的 Matrix 用户名（localpart）：给家人用户名的查重用（ADR-0045）。
    pub fn localparts(&self) -> Result<BTreeSet<String>, StoreError> {
        Ok(self
            .all()?
            .into_values()
            .flat_map(|bots| bots.bots.into_values())
            .filter_map(|entry| localpart(&entry.account.user_id).map(str::to_owned))
            .chain(self.pending_localparts()?)
            .collect())
    }

    /// 所有插件的 Bot 记录，按插件 ID 排序。
    pub fn all(&self) -> Result<BTreeMap<PluginId, PluginBots>, StoreError> {
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(source) => {
                return Err(StoreError::Io {
                    path: self.dir.clone(),
                    source,
                });
            }
        };
        let mut all = BTreeMap::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| PluginId::parse(s).ok())
            else {
                continue;
            };
            let bots: PluginBots = read_json(&path)?.unwrap_or_default();
            all.insert(id, bots);
        }
        Ok(all)
    }

    /// 主房间是 `room` 的 Bot 的用户名，扫所有插件的记录。
    pub fn localparts_in_room(&self, room: &str) -> Result<Vec<String>, StoreError> {
        Ok(self
            .all()?
            .into_values()
            .flat_map(|bots| bots.bots.into_values())
            .filter(|entry| entry.account.home_room == room)
            .filter_map(|entry| localpart(&entry.account.user_id).map(str::to_owned))
            .collect())
    }
}

pub(super) fn localpart(user_id: &str) -> Option<&str> {
    user_id.strip_prefix('@')?.split_once(':').map(|(l, _)| l)
}
