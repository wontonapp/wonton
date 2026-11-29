use std::path::{Path, PathBuf};

use super::super::manifest::PluginId;
use super::{Store, StoreError, create_private_dir};

impl Store {
    pub(in crate::plugin) fn bot_web_registry(&self) -> PathBuf {
        self.dir.join("bot-web").join("registrations.json")
    }

    pub(super) fn path(&self, id: &PluginId) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// 磁盘上的官方索引的路径。放在子目录里：这个目录下的 `*.json` 都是插件记录。
    pub fn index_cache(&self) -> PathBuf {
        self.dir.join("store").join("official-index.json")
    }

    /// 取来的帮助文档放在这里，按提交分目录（ADR-0034）。
    pub fn docs_cache(&self) -> PathBuf {
        self.dir.join("store").join("docs")
    }

    /// 每个人的语言：用户名到最近一次设备请求的 `Accept-Language` 原文（ADR-0043）。
    pub fn people_languages(&self) -> PathBuf {
        self.dir.join("store").join(PEOPLE_LANGUAGES)
    }

    pub(in crate::plugin) fn capabilities_path(&self) -> Result<PathBuf, StoreError> {
        let dir = self.dir.join("capabilities");
        create_private_dir(&dir)?;
        Ok(dir.join("connections.json"))
    }

    /// 主人的局域网设置（ADR-0019），在记录目录下的 `lan/choice.json` 里：放进子目录，不和插件记录混在一起。
    /// 出口容器只读挂载的目录：配置和两份名单。
    pub fn relay_dir(&self) -> PathBuf {
        self.dir.join("egress").join("relay")
    }
}

/// 记录每天用到的文件名。
const PEOPLE_LANGUAGES: &str = "people-languages.json";

/// 记每个人语言的目录：`<数据目录>/core/plugins/store/`。
pub fn people_languages_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("core").join("plugins").join("store")
}

pub(super) fn people_languages_file(data_dir: &Path) -> PathBuf {
    people_languages_dir(data_dir).join(PEOPLE_LANGUAGES)
}
