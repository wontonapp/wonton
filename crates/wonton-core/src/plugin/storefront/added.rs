//! 主人添加的来源（ADR-0031）：一个插件仓库，或者一个第三方索引。地址存在 `sources.json`，读到的内容只放内存。每个来源
//! 有自己的缓存和问题，一个坏了只影响它那一段；列表不等慢的来源。

mod entry;
mod manage;
mod queries;
mod read;
mod refresh;
mod saved;
mod target;
mod view;

use std::path::PathBuf;
use std::sync::Mutex;

use wonton_protocol::{SourceKind, StoreProblem, StoreUnreadable};

use super::super::gallery::IconSource;
use super::super::github::{GitHub, Repo};
use super::super::manifest::Manifest;
use entry::Source;

/// 商店里的一个来源，给 App 的视图用。
pub struct AddedView {
    pub address: String,
    pub kind: SourceKind,
    pub provider: String,
    pub name: Option<String>,
    pub repo: Option<Repo>,
    pub plugins: Vec<AddedPlugin>,
    pub fetched_at_ms: Option<u64>,
    pub problem: Option<StoreProblem>,
    pub unreadable: Vec<StoreUnreadable>,
}

pub struct AddedPlugin {
    pub source: String,
    pub provider: String,
    pub via_index: Option<String>,
    pub manifest: Manifest,
    pub icon: Option<IconSource>,
}

pub struct AddedSources {
    github: GitHub,
    path: PathBuf,
    sources: Mutex<Vec<Source>>,
    /// `sources.json` 读不了的原因。这时不能写，否则主人添加过的就都没了。
    unreadable: Option<String>,
}
