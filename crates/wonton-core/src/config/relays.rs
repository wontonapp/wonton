use std::path::PathBuf;

use crate::relay_settings::OwnerLayer;
use wonton_tunnel::relays::RelayTable;

use super::types::{ConfigError, invalid};

/// `WONTON_RELAYS`：不设时读文件里的主人配置（ADR-0048），写不合法当场报错。
pub(super) fn parse_relays(
    get: &impl Fn(&str) -> Option<String>,
) -> Result<Option<OwnerLayer>, ConfigError> {
    match get(wonton_tunnel::relays::RELAYS_VAR).filter(|text| !text.trim().is_empty()) {
        Some(text) => OwnerLayer::parse(&text)
            .map(Some)
            .map_err(|reason| invalid("WONTON_RELAYS", &reason)),
        None => Ok(None),
    }
}

/// 编译进来的默认中继（`WONTON_BUILTIN_RELAYS`，构建参数）。空着就是不预置我们自己的中继。
pub(super) fn builtin_relays(
    get: &impl Fn(&str) -> Option<String>,
) -> Result<RelayTable, ConfigError> {
    // 运行时环境变量优先（容器部署照 `.env` 填要生效），退回构建时写死的值。
    let text = get("WONTON_BUILTIN_RELAYS")
        .filter(|text| !text.trim().is_empty())
        .or_else(|| {
            option_env!("WONTON_BUILTIN_RELAYS")
                .filter(|text| !text.trim().is_empty())
                .map(str::to_owned)
        });
    match text {
        Some(text) => {
            RelayTable::parse(&text).map_err(|reason| invalid("WONTON_BUILTIN_RELAYS", &reason))
        }
        None => Ok(RelayTable::default()),
    }
}

/// 签名列表的地址和公钥：环境变量优先，其次是构建时内置的默认值。
pub(super) fn relay_list_var(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
) -> Option<String> {
    // 编译期常量名不能拼在 `option_env!` 里，按运行时读到的是哪个变量挑。
    let builtin = match name {
        "WONTON_RELAY_LIST_URL" => option_env!("WONTON_BUILTIN_RELAY_LIST_URL"),
        _ => option_env!("WONTON_BUILTIN_RELAY_LIST_PUBKEY"),
    };
    get(name)
        .filter(|value| !value.trim().is_empty())
        .or_else(|| builtin.map(str::to_owned))
}

/// 主人配置文件的路径：`none` 关掉，不设用数据目录里的 `core/relays.json`。
pub(super) fn relay_settings_file(
    get: &impl Fn(&str) -> Option<String>,
    data_dir: &std::path::Path,
) -> Option<PathBuf> {
    match get("WONTON_RELAYS_FILE") {
        Some(value) if value.trim().eq_ignore_ascii_case("none") => None,
        Some(value) if !value.trim().is_empty() => Some(PathBuf::from(value.trim())),
        _ => Some(data_dir.join("core").join("relays.json")),
    }
}
