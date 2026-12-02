//! 插件表变了以后按新的链接类别重画整条时间线。

use wonton_matrix::{TimelineEntry, Vector};
use wonton_protocol::TimelineDiff;

use super::super::super::agent_run::BotsView;
use super::super::super::links::LinkTargets;
use super::super::super::menu::Outbox;
use super::super::super::previews::Previews;
use super::super::super::read_mark::ReadMark;
use super::super::super::view::timeline_item;
use super::super::forward::Batch;
use super::View;
use super::send::send;
/// 插件表变了：整条时间线按现在的插件表重画一遍；没有条目时返回 `None`。
#[allow(clippy::too_many_arguments)] // 和 [`apply`](super::batch::apply) 一样，参数就是批处理要用的那几个。
pub(crate) fn relinked_batch(
    entries: &Vector<TimelineEntry>,
    read: &ReadMark,
    plugins: &crate::plugins::PluginsLink,
    sender: &Outbox,
    view: &mut View,
    bots: &BotsView,
    previews: &Previews,
) -> Option<Batch> {
    let links = LinkTargets::of(&plugins.view());
    let diffs = relinked(entries, read, &links, bots, previews);
    if diffs.is_empty() {
        return None;
    }
    Some(Batch::Sent(send(sender, entries, diffs, view, None), false))
}

/// 整条时间线按给定的插件表重画：链接的类别可能变。
pub(crate) fn relinked(
    entries: &Vector<TimelineEntry>,
    read: &ReadMark,
    links: &LinkTargets,
    bots: &BotsView,
    previews: &Previews,
) -> Vec<TimelineDiff> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| TimelineDiff::Set {
            index: u32::try_from(index).unwrap_or(u32::MAX),
            item: timeline_item(entry.clone(), read, links, bots, previews),
        })
        .collect()
}
