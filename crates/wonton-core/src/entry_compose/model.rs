//! 一轮要写的入口配置和它们按模型重写。

use std::path::Path;

use crate::home_service::Registration;

use super::files::{write_mounted_config, write_mounted_config_changed, write_private_changed};

/// 一轮要写的入口配置：实际服务的后缀、连接器地址、家名服务和公网访问总开关。
pub struct Config<'a> {
    pub domain: &'a str,
    pub connector: &'a str,
    pub registration: Option<&'a Registration>,
    pub relay_ca: Option<&'a Path>,
    /// 公网访问总开关；关着时公网前端的证书列表为空。
    pub public: bool,
}

/// 按给定模型重写入口配置和两份 crt-list（对账发现网络地址和装机时不一样时用）。落盘和权限照旧。
/// 内容没变的文件不重写，返回有没有文件真的改了。
pub fn write_model(
    install_dir: &Path,
    model: &crate::entry_haproxy::Model,
) -> anyhow::Result<bool> {
    let directory = install_dir.join("entry");
    std::fs::create_dir_all(&directory)?;
    let rendered = crate::entry_haproxy::render(model).map_err(anyhow::Error::msg)?;
    let mut changed =
        write_mounted_config_changed(&directory.join("haproxy.cfg"), &rendered.config)?;
    std::fs::create_dir_all(directory.join("certs"))?;
    changed |= write_private_changed(
        &directory.join("certs/public.crt-list"),
        &rendered.public_crt_list,
    )?;
    changed |= write_private_changed(
        &directory.join("certs/lan.crt-list"),
        &rendered.lan_crt_list,
    )?;
    Ok(changed)
}

/// 入口模型：只有联邦，连接器地址按实际网段。
pub(super) fn model(config: &Config) -> crate::entry_haproxy::Model {
    let mut model = crate::entry_haproxy::Model::federation_only(config.domain, config.domain);
    model.connectors = vec![config.connector.to_owned()];
    model.public = config.public;
    model
}

/// 内容有变才重写入口配置和两份 crt-list，返回是否写了：容器每轮都读这些文件。
pub(super) fn refresh_model(dir: &Path, config: &Config) -> anyhow::Result<bool> {
    let directory = dir.join("entry");
    std::fs::create_dir_all(directory.join("certs"))?;
    let rendered = crate::entry_haproxy::render(&model(config)).map_err(anyhow::Error::msg)?;
    let mut changed = false;
    for (name, content) in [
        ("haproxy.cfg", &rendered.config),
        ("certs/public.crt-list", &rendered.public_crt_list),
        ("certs/lan.crt-list", &rendered.lan_crt_list),
    ] {
        let path = directory.join(name);
        if std::fs::read_to_string(&path).ok().as_deref() == Some(content.as_str()) {
            continue;
        }
        // haproxy.cfg 是单文件挂载：改名会让容器继续看旧 inode；crt-list 在挂载的目录里，可以换新文件。
        if name == "haproxy.cfg" {
            write_mounted_config(&path, content)?;
        } else {
            crate::install::write_private(&path, content)?;
        }
        changed = true;
    }
    Ok(changed)
}
