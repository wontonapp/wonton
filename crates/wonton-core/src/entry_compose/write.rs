//! 按设置写入口和连接器配置。

use std::path::Path;

use crate::entry_settings::EntrySettings;

use super::connector::write_connector;
use super::model::{Config, refresh_model};
use super::permissions::prepare_permissions;

/// 写入口配置和连接器配置，返回入口配置有没有变。
pub fn sync(dir: &Path, config: &Config) -> anyhow::Result<bool> {
    let changed = refresh_model(dir, config)?;
    write_connector(dir, config)?;
    prepare_permissions(dir)?;
    Ok(changed)
}

pub fn write(install_dir: &Path, settings: &EntrySettings) -> anyhow::Result<()> {
    // 已发布的证书还不认识新后缀时按旧名字写，别让入口拿着对不上的 crt-list 起。
    let names =
        crate::entry_certificate::published_names(&install_dir.join("entry/certs/site.pem"));
    let domain = crate::entry_certificate::served_suffix(&names, &settings.domain);
    sync(
        install_dir,
        &Config {
            domain: &domain,
            connector: crate::entry_haproxy::CONNECTOR_ADDRESS,
            registration: settings.registration.as_ref(),
            relay_ca: settings.relay_ca.as_deref(),
            public: true,
        },
    )?;
    Ok(())
}
