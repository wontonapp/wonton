use std::collections::BTreeMap;

use wonton_protocol::{LanChoice, RegistryMirrorUpdate};

use super::super::egress::settings::StoredEgress;
use super::super::manifest::PluginId;
use super::{Store, StoreError, create_private_dir, read_json, write_json};

impl Store {
    /// 主人在 App 里存下的出网代理设置。
    pub fn egress_settings(&self) -> Result<Option<StoredEgress>, StoreError> {
        read_json(&self.dir.join("egress").join("settings.json"))
    }

    pub fn save_egress_settings(&self, settings: &StoredEgress) -> Result<(), StoreError> {
        let dir = self.dir.join("egress");
        create_private_dir(&dir)?;
        write_json(&dir.join("settings.json"), settings)
    }

    pub fn registry_mirror(&self) -> Result<Option<RegistryMirrorUpdate>, StoreError> {
        read_json(&self.dir.join("registry-mirror").join("settings.json"))
    }

    pub fn save_registry_mirror(&self, settings: &RegistryMirrorUpdate) -> Result<(), StoreError> {
        let dir = self.dir.join("registry-mirror");
        create_private_dir(&dir)?;
        write_json(&dir.join("settings.json"), settings)
    }

    pub fn lan_choice(&self) -> Result<Option<LanChoice>, StoreError> {
        read_json(&self.dir.join("lan").join("choice.json"))
    }

    pub fn save_lan_choice(&self, choice: &LanChoice) -> Result<(), StoreError> {
        let dir = self.dir.join("lan");
        create_private_dir(&dir)?;
        write_json(&dir.join("choice.json"), choice)
    }

    /// 保留数据时只保留标签，不保留已卸载插件记录或开关。
    pub(crate) fn retained_entry_labels(&self) -> Result<BTreeMap<String, String>, StoreError> {
        Ok(read_json(&self.dir.join("entry-labels").join("retained.json"))?.unwrap_or_default())
    }

    pub(crate) fn retain_entry_label(
        &self,
        id: &PluginId,
        label: Option<&str>,
    ) -> Result<(), StoreError> {
        let dir = self.dir.join("entry-labels");
        create_private_dir(&dir)?;
        let mut labels = self.retained_entry_labels()?;
        match label {
            Some(label) => {
                labels.insert(id.to_string(), label.to_owned());
            }
            None => {
                labels.remove(&id.to_string());
            }
        }
        write_json(&dir.join("retained.json"), &labels)
    }
}
