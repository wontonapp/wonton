//! 入口目录里文件的落盘：单文件挂载保住 inode，内容没变就不动文件。

use std::path::Path;

use anyhow::Context;

pub(super) fn write_private_changed(path: &Path, text: &str) -> anyhow::Result<bool> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(false);
    }
    crate::install::write_private(path, text)?;
    Ok(true)
}

/// 和 [`write_mounted_config`] 一样写单文件挂载，但内容没变就不动文件。
pub(super) fn write_mounted_config_changed(path: &Path, text: &str) -> anyhow::Result<bool> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return Ok(false);
    }
    write_mounted_config(path, text)?;
    Ok(true)
}

// 单文件 bind mount 固定 inode，重命名会让运行中的容器继续看到旧配置。
pub(super) fn write_mounted_config(path: &Path, text: &str) -> anyhow::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    // 上一版把要写的文件漏了时 Docker 会在宿主侧把挂载源建成目录；改名换不掉目录，先删掉。
    if path.is_dir() {
        std::fs::remove_dir_all(path).with_context(|| format!("替换目录 {}", path.display()))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    Ok(())
}
