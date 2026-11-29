use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use wonton_protocol::{PluginLimits, PluginWriter};

use super::super::github_source::Origin;
use super::super::languages::Languages;
use super::super::manifest::{Manifest, ManifestExt, Permission, PluginId};
use super::super::package_files::PackageFiles;
use super::StoreError;

/// 安装时交给某个服务的一个宿主设备（ADR-0036）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledDevice {
    pub service: String,
    pub class: super::super::manifest::DeviceClass,
    /// 宿主上的 by-id 路径（NVMe 的控制器是 `/dev/nvmeN`）。
    pub source: String,
    /// 容器里的路径。
    pub target: String,
    /// 给主人看的设备名，设备不在时详情页写它。
    #[serde(default)]
    pub name: String,
    pub gid: u32,
    pub system: bool,
    /// 授权此服务对这块 NVMe 使用 SYS_ADMIN；旧记录缺此字段时不授予。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nvme_admin: bool,
}

/// 一项可选权限现在开着，以及是谁、什么时候打开的（ADR-0057）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnabledPermission {
    pub permission: Permission,
    /// Unix 秒。
    pub since: u64,
    pub opened_by: OpenedBy,
}

/// 打开一项可选权限的人。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum OpenedBy {
    Owner,
    Bot { plugin_id: String, title: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledRecord {
    pub id: PluginId,
    #[serde(default)]
    pub lifecycle: wonton_protocol::PluginLifecycle,
    pub version: String,
    /// 原始 compose 文本。
    pub source: String,
    /// 插件包里被引用的文件，供审计、恢复和升级比对。JSON 里是 base64。
    #[serde(
        default,
        skip_serializing_if = "PackageFiles::is_empty",
        with = "base64_map"
    )]
    pub files: PackageFiles,
    pub granted_permissions: Vec<Permission>,
    /// 主人或 Bot 打开了的可选项（ADR-0057）；关着的可选项不在这里。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enabled_permissions: Vec<EnabledPermission>,
    /// 主人选的宿主设备（ADR-0036）：升级保留，卸载随记录删掉。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<InstalledDevice>,
    #[serde(default, skip_serializing_if = "limits_empty")]
    pub limits: PluginLimits,
    /// 随核心镜像附带、由核心预装和维护。上传的和从商店/来源装的为 false。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bundled: bool,
    /// 开关 `lan_webui`（见 [`super::super::lan::webui`]），默认关。
    #[serde(default)]
    pub lan_webui: bool,
    /// 宿主网络网页和 MCP 服务的中继（见 [`super::super::host_relay`]）。
    #[serde(default)]
    pub relays: Vec<super::super::host_relay::HostRelay>,
    /// 装好后直连宿主网络的网页连不上：本机防火墙可能挡住了局域网设备。
    #[serde(default)]
    pub firewalled: bool,
    /// 容器的环境变量里有代理变量（ADR-0023）：和现在的设置对不上时要重建。
    #[serde(default)]
    pub proxied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oidc_client_secret: Option<String>,
    pub installed_at: u64,
    /// 按来源装的插件从哪里来（来源、tag、提交）；上传的和预装的为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// 写这个插件的 Agent（ADR-0033）；只有 Agent 经 outbox 装的插件才有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written_by: Option<PluginWriter>,
    /// 主人打开的“每次都问”：这个 Agent 每次更新都发卡片。只在 written_by 有值时有意义。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ask_every_update: bool,
    /// 入口上的标签（`<标签>.<后缀>`），装的时候定下，升级和重启不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_label: Option<String>,
    /// 客户端入口的开关（ADR-0021，见 [`crate::clients::state`]）：局域网、公网，默认全关。开关接口在 C7。
    #[serde(default)]
    pub clients_entries: crate::clients::state::ClientsEntries,
    /// `clients.http.auth.app` 的 `setup_done` 曾查到过完成（退出码 0）。之后得 1 才说明数据被
    /// 清空或恢复过（关闭入口并通知主人，ADR-0022）；从没注册过的应用得 1 只是主人还没注册，
    /// 入口保持开、回 409，不能把首次注册的入口关死。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub setup_done_ever: bool,
    /// 主人设置的普通值（ADR-0077）：属性名 → JSON。明文可读，不是凭据。
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub settings: std::collections::BTreeMap<String, serde_json::Value>,
    /// 设置最后保存的时间，Unix 毫秒；没改过时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings_changed_ms: Option<u64>,
    /// 静态网页的文件摘要（相对 `static_web.root` 的路径 → sha256），算插件包摘要用；文件本身只在托管目录里（ADR-0080）。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub static_files: super::super::package::static_files::StaticHashes,
    /// 副作用账本里的托管目录：这个插件在哪些托管能力下有自己的子目录（ADR-0080 第 2 节）。卸载照它撤。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosted: Vec<String>,
    /// 安装时选中的显卡厂商（ADR-0099）：重建、重启、核心升级都用它换镜像，主机换了显卡也不悄悄换。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_vendor: Option<super::super::requirements::GpuVendor>,
}

impl InstalledRecord {
    pub(in crate::plugin) fn has_nvme_admin(&self) -> bool {
        self.devices.iter().any(|device| {
            device.class == super::super::manifest::DeviceClass::Disk
                && device.target.starts_with("/dev/nvme")
                && device.nvme_admin
        })
    }

    /// 记录里的插件包：引用的文件之外，静态网页只有文件摘要（文件在托管目录里）。
    pub fn package(
        &self,
        langs: &super::super::languages::Languages,
    ) -> Result<super::super::package::PluginPackage, super::super::package::PackageError> {
        let mut package = super::super::package::PluginPackage::with_files(
            &self.source,
            self.files.clone(),
            langs,
        )?
        .with_static_hashes(self.static_files.clone());
        package.origin = self.origin.clone();
        Ok(package)
    }

    /// 记录里开着的可选权限。
    pub fn enabled(&self) -> Vec<Permission> {
        self.enabled_permissions
            .iter()
            .map(|item| item.permission.clone())
            .collect()
    }

    /// 这份记录对 `manifest` 的生效集：必需权限加上开着的可选项。
    pub fn effective_permissions(&self, manifest: &Manifest) -> Vec<Permission> {
        manifest.effective_permissions(&self.enabled())
    }
}

/// 一个记录文件。ID 取自文件名，所以记录读不出或已损坏时也知道是哪个插件。
#[derive(Debug)]
pub struct RecordFile {
    pub id: PluginId,
    pub record: Result<InstalledRecord, StoreError>,
}

fn limits_empty(limits: &PluginLimits) -> bool {
    *limits == PluginLimits::default()
}

/// 名字 → 字节内容的映射在 JSON 里以 base64 保存（插件包的文件、插件密钥）。
pub mod base64_map {
    use std::collections::BTreeMap;

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        map: &BTreeMap<String, Vec<u8>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_map(map.iter().map(|(name, data)| (name, STANDARD.encode(data))))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<String, Vec<u8>>, D::Error> {
        BTreeMap::<String, String>::deserialize(deserializer)?
            .into_iter()
            .map(|(name, text)| {
                let data = STANDARD
                    .decode(&text)
                    .map_err(|e| D::Error::custom(format!("{name} 不是合法的 base64：{e}")))?;
                Ok((name, data))
            })
            .collect()
    }
}

pub(super) fn read_record(
    path: &Path,
    id: &PluginId,
    langs: &Languages,
) -> Result<InstalledRecord, StoreError> {
    let corrupt = |message: String| StoreError::Corrupt {
        path: path.to_owned(),
        message,
    };
    let text = fs::read_to_string(path).map_err(|source| StoreError::Io {
        path: path.to_owned(),
        source,
    })?;
    let record: InstalledRecord =
        serde_json::from_str(&text).map_err(|e| corrupt(e.to_string()))?;
    if &record.id != id {
        return Err(corrupt(crate::l10n::text(
            langs,
            "plugin-settings-store-record-id-mismatch",
            &[
                ("record", record.id.to_string().into()),
                ("file", id.to_string().into()),
            ],
        )));
    }
    Ok(record)
}
