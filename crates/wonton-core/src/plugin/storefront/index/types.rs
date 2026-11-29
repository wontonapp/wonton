use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wonton_protocol::StoreUnreadable;

use super::super::super::github::Repo;
use super::super::super::manifest::Manifest;
use super::super::super::registry_mirror::mirrors::Mirrors;
use super::super::onboarding::OnboardingCatalog;

/// 核心读得懂的索引格式。
pub const FORMAT: u32 = 1;

/// 帮助文档的最新提交（ADR-0034）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DocsSpec {
    /// `github:<owner>/<repo>`，不带版本。
    pub source: String,
    pub commit: String,
    /// 这份文档要的最低核心版本。
    pub min_core: String,
    /// 路径 → sha256 的十六进制。
    pub files: BTreeMap<String, String>,
}

/// 索引里的一个插件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexEntry {
    /// `github:<owner>/<repo>` 或 `github:<owner>/<repo>/<子目录>`，不带版本。
    pub source: String,
    pub version: String,
    pub commit: String,
    /// 插件包的全部文件：路径 → sha256 的十六进制。
    pub files: BTreeMap<String, String>,
    /// `docker-compose.yml` 的原文。
    pub compose: String,
    /// 清单里的 `license`，给不读 compose 的索引使用方；写了就和清单核对，对不上时这一项读不懂。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// 清单里的 `license_url`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license_url: Option<String>,
}

/// 读懂、核对过的一项。
#[derive(Debug, Clone)]
pub struct Listed {
    pub entry: IndexEntry,
    pub repo: Repo,
    /// 插件包在仓库里的子目录；根目录时为空。
    pub subdir: Option<String>,
    pub manifest: Manifest,
}

/// 读懂的索引：能用的项，和读不懂、对不上的项。
#[derive(Debug, Clone, Default)]
pub struct Index {
    pub name: Option<String>,
    pub plugins: Vec<Listed>,
    pub skipped: Vec<StoreUnreadable>,
    pub docs: Option<DocsSpec>,
    /// `docs` 读不懂的原因。
    pub docs_problem: Option<String>,
    pub onboarding: Option<OnboardingCatalog>,
    /// `onboarding` 读不懂的原因。
    pub onboarding_problem: Option<String>,
    pub registry_mirrors: Mirrors,
    pub registry_mirrors_problem: Option<String>,
}
