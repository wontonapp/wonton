//! 插件要主人填的密钥：列表、展开取单个值、收起，换服务器或换插件时清掉。

mod dispatch;
mod hide;
mod list;
mod problem;
mod show;

use std::collections::HashMap;

use tokio::task::AbortHandle;

#[derive(Default)]
pub(super) struct Local {
    pub(super) epoch: u64,
    pub(super) request: u64,
    pub(super) list: Option<AbortHandle>,
    pub(super) rows: HashMap<String, (u64, AbortHandle)>,
}

impl Local {
    pub(super) fn clear(&mut self) {
        self.epoch += 1;
        if let Some(list) = self.list.take() {
            list.abort();
        }
        for (_, (_, task)) in self.rows.drain() {
            task.abort();
        }
    }
}
