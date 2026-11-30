//! 安装决策的完整输入，安装流程和依赖预检共用。

use std::collections::BTreeMap;

use super::super::manifest::Permission;
use super::super::package::PluginPackage;
use super::super::store::EnabledPermission;

pub(in crate::plugin) struct InstallDecision {
    pub package: PluginPackage,
    pub granted: Vec<Permission>,
    pub enabled: Vec<EnabledPermission>,
    pub lan_webui: bool,
    pub targets: Option<BTreeMap<String, String>>,
    /// 主人选的设备（ADR-0036）。
    pub devices: Vec<String>,
}
