//! 仓库、tag 和搜索结果的类型。

/// GitHub 上的一个仓库：`owner/name`。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Repo {
    pub owner: String,
    pub name: String,
}

impl std::fmt::Display for Repo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.owner, self.name)
    }
}

/// 仓库里的一个 tag：名字（不带 `refs/tags/`）和它指向的提交（注解 tag 已经剥到提交）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub commit: String,
}

/// 搜索结果里的一个仓库。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub repo: Repo,
    pub stars: u32,
    /// 最近一次推送的时间（GitHub 给的原文）：没变就不用重读这个仓库。
    pub pushed_at: String,
}

/// 搜索的一页。
#[derive(Debug, Clone, Default)]
pub struct SearchPage {
    pub repos: Vec<Found>,
    /// 一共有多少个，GitHub 最多给前 1000 个。
    pub total: u32,
}
