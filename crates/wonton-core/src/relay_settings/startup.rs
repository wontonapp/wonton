use std::path::PathBuf;

use wonton_tunnel::relays::RelayTable;

use super::owner::OwnerLayer;
use crate::config::Config;

/// 打开设置时的输入：编译进来的默认表、签名列表地址和公钥、环境变量和出网代理。
pub struct Startup {
    pub(crate) builtin: RelayTable,
    pub(crate) signed_url: Option<String>,
    pub(crate) signed_pubkey: Option<String>,
    pub(crate) env: Option<OwnerLayer>,
    pub(crate) file: Option<PathBuf>,
    /// 读签名列表时的出网代理；`WONTON_EGRESS_PROXY` 或安装时检测到的那个。
    pub(crate) proxy: Option<String>,
}

impl Startup {
    pub fn from_config(cfg: &Config) -> Self {
        Self {
            builtin: cfg.builtin_relays.clone(),
            signed_url: cfg.relay_list_url.clone(),
            signed_pubkey: cfg.relay_list_pubkey.clone(),
            env: cfg.relays.clone(),
            file: cfg.relay_settings_file.clone(),
            proxy: cfg
                .egress_proxy
                .as_ref()
                .or(cfg.egress_proxy_detected.as_ref())
                .map(|proxy| proxy.text().to_owned()),
        }
    }
}
