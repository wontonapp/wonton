//! 入口目录的属主和权限：容器里的 HAProxy 以 99 跑，只给 600/700。

use std::os::unix::fs::{MetadataExt, PermissionsExt, lchown};
use std::path::Path;

pub fn prepare_permissions(dir: &Path) -> anyhow::Result<()> {
    for name in [
        "haproxy.cfg",
        "certs/public.crt-list",
        "certs/lan.crt-list",
        "connector.cfg",
        "lan-forward.cfg",
        "frpc.json",
        "relay-ca.pem",
        "certs",
        "certs/site.pem",
        "certs/site.key",
    ] {
        let path = dir.join("entry").join(name);
        let Ok(meta) = std::fs::metadata(&path) else {
            continue;
        };
        if meta.uid() == 0 {
            lchown(&path, Some(99), Some(99))?;
        }
        std::fs::set_permissions(
            &path,
            std::fs::Permissions::from_mode(if meta.is_dir() { 0o700 } else { 0o600 }),
        )?;
    }
    Ok(())
}
