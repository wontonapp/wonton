//! 去来源读，读得慢的留在后台。

use std::sync::Arc;
use std::time::Duration;

use super::super::COMMUNITY_TTL;
use super::super::OFFICIAL_TTL;
use super::AddedSources;
use super::read::{read, store_failure};
use super::saved::{Saved, SavedKind};
use super::target::Target;
use crate::plugin::languages::Languages;

/// 列表最多等读得快的来源这么久，读得慢的接着在后台读。
const LIST_WAIT: Duration = Duration::from_secs(3);

impl AddedSources {
    /// 读该读的来源，最多等 [`LIST_WAIT`]；没读完的接着在后台读。
    pub async fn refresh(self: &Arc<Self>, refresh: bool, langs: &Languages) {
        let due: Vec<Saved> = self
            .sources()
            .iter_mut()
            .filter(|s| {
                let ttl = match s.saved.kind {
                    SavedKind::Repo => COMMUNITY_TTL,
                    SavedKind::Index => OFFICIAL_TTL,
                };
                !s.reading && s.section.due(ttl, refresh)
            })
            .map(|s| {
                s.reading = true;
                s.saved.clone()
            })
            .collect();
        let reads = due.into_iter().map(|saved| {
            let this = Arc::clone(self);
            let langs = langs.clone();
            tokio::spawn(async move { this.read_one(saved, &langs).await })
        });
        let all = futures_util::future::join_all(reads);
        if tokio::time::timeout(LIST_WAIT, all).await.is_err() {
            tracing::debug!("有的来源还没读完，先给上次的结果");
        }
    }

    async fn read_one(&self, saved: Saved, langs: &Languages) {
        let result = match Target::of(&saved, langs) {
            Ok(target) => read(&self.github, &target, langs).await,
            Err(e) => Err(e),
        };
        let mut sources = self.sources();
        let Some(source) = sources
            .iter_mut()
            .find(|s| s.saved.address == saved.address)
        else {
            return;
        };
        source.reading = false;
        match result {
            Ok(contents) => source.section.succeeded(contents, None),
            Err(e) => {
                tracing::warn!(address = %saved.address, error = %e, "添加的来源没读到");
                source.section.failed(store_failure(&e), e.to_string());
            }
        }
    }
}
