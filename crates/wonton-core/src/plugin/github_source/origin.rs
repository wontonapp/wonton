//! 插件包的来路：信得过到什么程度，写进安装记录里的字段。

use serde::{Deserialize, Serialize};

use super::super::index_location::IndexLocation;
use super::super::languages::Languages;
use super::parse::SCHEME;

/// 按来源装的插件信得过到什么程度（ADR-0017 的“信任和权限”）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    /// 官方索引里审核过的版本，文件按索引记的 sha256 核对过。
    Official,
    /// GitHub 上的社区插件，没有审核过。
    #[default]
    Community,
}

/// 插件包是从哪里取来的，写进安装记录；上传的和预装的插件没有。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// 不带版本的来源，如 `github:owner/repo` 或 `github:owner/repo/agents/codex`：商店和详情页用它。
    pub repo: String,
    /// 装的 tag；按提交装的为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    pub commit: String,
    #[serde(default)]
    pub trust: Trust,
    /// 经第三方索引装的：它在索引里的来源，`index+<索引地址>#<插件 ID>`。升级看这个索引，不看仓库的 tag（ADR-0031）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<String>,
}

impl Origin {
    /// 带着 tag 或提交的来源，如 `github:owner/repo@v1.2.0`：按它能再取到同一个插件包。
    pub fn source(&self) -> String {
        if let Some(index) = &self.index {
            return index.clone();
        }
        format!(
            "{}@{}",
            self.repo,
            self.tag.as_ref().unwrap_or(&self.commit)
        )
    }

    /// 经第三方索引装的：索引的主机。
    pub fn via_index(&self) -> Option<String> {
        // 只取主机名，语言无关；读不懂 index 来源时本来就不给。
        let (location, _) =
            IndexLocation::of_item_source(self.index.as_deref()?, &Languages::default()).ok()?;
        Some(location.provider())
    }

    /// 仓库里这个插件包所在位置的网页：目录链接，根目录时就是仓库。
    pub fn repository_url(&self) -> String {
        let base = format!("https://{}", self.provider());
        match self
            .repo
            .strip_prefix(SCHEME)
            .and_then(|p| p.splitn(3, '/').nth(2))
        {
            Some(subdir) => format!("{base}/tree/{}/{subdir}", self.commit),
            None => base,
        }
    }

    /// 核心能核实的提供方，如 `github.com/owner/repo`（ADR-0031）：子目录不影响。
    pub fn provider(&self) -> String {
        let path = self.repo.strip_prefix(SCHEME).unwrap_or(&self.repo);
        let mut parts = path.split('/');
        format!(
            "github.com/{}/{}",
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default()
        )
    }
}
