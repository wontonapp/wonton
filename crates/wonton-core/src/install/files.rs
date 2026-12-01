//! 安装目录里的文件：私密的 0600、公开的 0644，都先写临时文件再改名。

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use anyhow::Context;

pub(crate) fn write_private(path: &Path, text: &str) -> anyhow::Result<()> {
    write_file(path, text, 0o600)
}

/// 不保密的生成物（信任包、系统根）：主机上都能读，容器里按普通文件用。
pub(crate) fn write_public(path: &Path, text: &str) -> anyhow::Result<()> {
    write_file(path, text, 0o644)
}

/// 先删掉挡路的目录（旧版对账没写文件就建了容器，Docker 把缺的挂载源建成了目录，改名盖不过目录），
/// 再写临时文件、改名：中途失败不会留下写了一半的文件。
pub(super) fn write_file(path: &Path, text: &str, mode: u32) -> anyhow::Result<()> {
    let tmp = path.with_extension("tmp");
    if path.is_dir() {
        fs::remove_dir_all(path).with_context(|| format!("替换目录 {}", path.display()))?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(mode)
        .open(&tmp)
        .with_context(|| format!("写入 {}", tmp.display()))?;
    // 上次中途失败留下的临时文件权限可能不对，`mode` 只在新建时生效。
    file.set_permissions(fs::Permissions::from_mode(mode))?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&tmp, path).with_context(|| format!("写入 {}", path.display()))
}
