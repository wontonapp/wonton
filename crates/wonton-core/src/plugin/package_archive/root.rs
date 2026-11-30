//! compose 所在的目录。

use super::super::languages::Languages;
use super::super::package_files::COMPOSE_FILE;
use super::Archive;
use crate::l10n::text;

/// macOS 的“压缩”放资源分支的目录，和插件包无关。
const MACOS_METADATA: &str = "__MACOSX";

impl Archive {
    /// compose 所在的目录：根目录，或者唯一一个一级目录（GitHub 的 “Download ZIP” 把所有文件放在 `仓库-版本/` 下）。
    /// 空字符串是根目录，否则带结尾的 `/`。
    pub fn root(&self, langs: &Languages) -> Result<String, String> {
        let entries = self.entries(langs)?;
        if entries.iter().any(|(path, _)| path == COMPOSE_FILE) {
            return Ok(String::new());
        }
        let mut roots = entries.iter().filter_map(|(path, _)| {
            let (dir, name) = path.split_once('/')?;
            (name == COMPOSE_FILE && dir != MACOS_METADATA).then_some(dir)
        });
        match (roots.next(), roots.next()) {
            (Some(dir), None) => Ok(format!("{dir}/")),
            (Some(a), Some(b)) => Err(text(
                langs,
                "plugin-install-arch-two-roots",
                &[("a", a.into()), ("b", b.into())],
            )),
            (None, _) => Err(text(langs, "plugin-install-arch-missing-compose", &[])),
        }
    }
}
