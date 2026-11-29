//! 一次入口配置变更的旧内容，写失败时逐个恢复。

use std::path::Path;

use super::files::write_mounted_config;
use super::permissions::prepare_permissions;

/// 一次入口配置变更的旧内容；某一文件写失败也必须逐个恢复全部文件。
pub(crate) struct ModelSnapshot(Vec<(std::path::PathBuf, Option<String>)>);

impl ModelSnapshot {
    pub(crate) fn read(install_dir: &Path) -> anyhow::Result<Self> {
        let mut files = Vec::new();
        for name in ["haproxy.cfg", "certs/public.crt-list", "certs/lan.crt-list"] {
            let path = install_dir.join("entry").join(name);
            // 旧版把挂载源建成了目录：和“还没有这个文件”一样，回滚时按文件重写。
            if path.is_dir() {
                files.push((path, None));
                continue;
            }
            let content = match std::fs::read_to_string(&path) {
                Ok(content) => Some(content),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            };
            files.push((path, content));
        }
        Ok(Self(files))
    }

    pub(crate) fn restore(self, install_dir: &Path) -> anyhow::Result<()> {
        let mut failures = Vec::new();
        for (path, content) in self.0 {
            let result = match content {
                Some(content) if path.ends_with("haproxy.cfg") => {
                    write_mounted_config(&path, &content)
                }
                Some(content) => crate::install::write_private(&path, &content),
                None if path.is_dir() => std::fs::remove_dir_all(&path).map_err(Into::into),
                None => match std::fs::remove_file(&path) {
                    Ok(()) => Ok(()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(error) => Err(error.into()),
                },
            };
            if let Err(error) = result {
                failures.push(format!("{}: {error:#}", path.display()));
            }
        }
        if let Err(error) = prepare_permissions(install_dir) {
            failures.push(format!("恢复权限: {error:#}"));
        }
        anyhow::ensure!(failures.is_empty(), "{}", failures.join("；"));
        Ok(())
    }
}
