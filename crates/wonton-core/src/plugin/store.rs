//! 已安装插件的记录：每个插件一个 JSON 文件，核心重启后据此恢复路由和 OIDC 客户端。
//!
//! 记录里有整个插件包（compose 原文和它引用的文件）和 OIDC 客户端密钥，文件权限设为 0600。

use std::path::PathBuf;

use super::bots::BotStore;
use super::models::ModelKeyStore;
use super::pins::PinStore;
use super::preinstall::PreinstallMarks;
use super::save_grants::SaveGrantStore;
use super::secrets::SecretStore;
use super::tool_policy::ToolPolicy;

mod errors;
mod io;
mod languages;
mod open;
mod paths;
mod permissions;
mod record;
mod records;
mod settings;
#[cfg(test)]
mod tests;

pub use self::errors::StoreError;
#[cfg(test)]
pub(crate) use self::io::DIR_SYNC_FAILURES;
pub(crate) use self::io::{
    create_private_dir, read_json, remove_file, sync_dir, write_json, write_json_synced,
};
pub use self::languages::{read_owner_languages, read_people_languages, read_person_languages};
pub use self::paths::people_languages_dir;
pub use self::permissions::{parse_enabled, parse_permissions, permission_set};
pub(super) use self::record::base64_map;
pub use self::record::{EnabledPermission, InstalledDevice, InstalledRecord, OpenedBy, RecordFile};

pub struct Store {
    dir: PathBuf,
    writes: std::sync::Mutex<()>,
    secrets: SecretStore,
    bots: BotStore,
    pins: PinStore,
    model_keys: ModelKeyStore,
    preinstalled: PreinstallMarks,
    save_grants: SaveGrantStore,
    tool_policy: ToolPolicy,
}
