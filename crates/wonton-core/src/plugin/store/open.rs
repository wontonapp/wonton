use std::path::PathBuf;

use super::super::bots::BotStore;
use super::super::models::ModelKeyStore;
use super::super::pins::PinStore;
use super::super::preinstall::PreinstallMarks;
use super::super::save_grants::SaveGrantStore;
use super::super::secrets::SecretStore;
use super::super::tool_policy::ToolPolicy;
use super::{Store, StoreError, create_private_dir};

impl Store {
    pub fn open(dir: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let dir = dir.into();
        create_private_dir(&dir)?;
        // 记录目录顶层的 `*.json` 都当插件记录，这个文件要放进子目录。
        let tool_policy = dir.join("tool-policy");
        create_private_dir(&tool_policy)?;
        Ok(Self {
            writes: std::sync::Mutex::new(()),
            secrets: SecretStore::new(dir.join("secrets")),
            bots: BotStore::new(dir.join("bots")),
            pins: PinStore::new(dir.join("pins")),
            model_keys: ModelKeyStore::new(dir.join("model-keys")),
            preinstalled: PreinstallMarks::new(dir.join("preinstalled")),
            save_grants: SaveGrantStore::new(dir.join("save-grants")),
            tool_policy: ToolPolicy::load(tool_policy.join("policy.json")),
            dir,
        })
    }

    /// 主人对确认的放宽，在记录目录下的 `tool-policy/` 里。
    pub fn tool_policy(&self) -> &ToolPolicy {
        &self.tool_policy
    }

    /// 插件密钥库，在记录目录下的 `secrets/` 里。和记录分开存：不删数据的卸载删掉记录，密钥还在。
    pub fn secrets(&self) -> &SecretStore {
        &self.secrets
    }

    /// 插件的 Bot 记录，在记录目录下的 `bots/` 里，保留的规则同密钥。
    pub fn bots(&self) -> &BotStore {
        &self.bots
    }

    /// 原来 Bot 钉的页面，在记录目录下的 `pins/` 里；只读，见 [`super::super::pins`]。
    pub fn pins(&self) -> &PinStore {
        &self.pins
    }

    /// 插件的模型网关凭据，在记录目录下的 `model-keys/` 里，卸载时删除。
    pub fn model_keys(&self) -> &ModelKeyStore {
        &self.model_keys
    }

    /// Bot 能往哪些路径存文件，在记录目录下的 `save-grants/` 里，卸载时删除（保留数据也删）。
    pub fn save_grants(&self) -> &SaveGrantStore {
        &self.save_grants
    }

    /// 默认插件装过一次的标记，在记录目录下的 `preinstalled/` 里，卸载时保留。
    pub fn preinstalled(&self) -> &PreinstallMarks {
        &self.preinstalled
    }
}
