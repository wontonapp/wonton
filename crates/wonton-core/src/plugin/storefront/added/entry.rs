//! 一个来源在内存里的样子，和读到的内容。

use std::collections::HashMap;

use super::super::super::gallery::IconSource;
use super::super::super::manifest::Manifest;
use super::super::Section;
use super::super::index::Index;
use super::saved::Saved;

/// 读到的内容。
#[derive(Clone)]
pub(super) enum Contents {
    Repo {
        manifest: Box<Manifest>,
        icon: Option<IconSource>,
    },
    Index {
        index: Box<Index>,
        icons: HashMap<String, IconSource>,
    },
}

pub(super) struct Source {
    pub(super) saved: Saved,
    pub(super) section: Section<Contents>,
    pub(super) reading: bool,
}
