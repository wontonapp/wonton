//! 旁聊情况重算以后，把显示变了的卡片、结果行和根重画一遍。

use wonton_matrix::{ChatRoom, EntryKind, TimelineEntry, Vector};
use wonton_protocol::TimelineDiff;

use super::super::super::agent_run::BotsView;
use super::super::super::menu::Outbox;
use super::super::super::previews::Previews;
use super::super::super::read_mark::ReadMark;
use super::super::super::side_chat::{SideChatsView, Support};
use super::super::super::view::timeline_item;
use super::super::forward::Batch;
use super::super::recompute::links_of;
use super::View;
use super::send::send;

/// 旁聊情况重算以后：卡片、结果行、根的显示变了的发 `Set`，头部变了也发一批；都没变时返回 `None`。
#[allow(clippy::too_many_arguments)] // 同 [`apply`](super::batch::apply)，参数就是批处理要用的那几个。
pub(crate) async fn side_chat_batch(
    room: &ChatRoom,
    support: &Support,
    entries: &Vector<TimelineEntry>,
    read: &ReadMark,
    plugins: &crate::plugins::PluginsLink,
    sender: &Outbox,
    view: &mut View,
    bots: &mut BotsView,
    previews: &Previews,
) -> Option<Batch> {
    let side_chats = SideChatsView::load(room, bots.supports(support, room)).await;
    if &side_chats == bots.side_chats() {
        return None;
    }
    let header_changed = sender.set_side_chat(side_chats.header());
    let next = bots.with_side_chats(side_chats);
    let links = links_of(plugins);
    let diffs: Vec<TimelineDiff> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            matches!(&entry.kind, EntryKind::Message(message) if SideChatsView::affects(message))
        })
        .filter_map(|(index, entry)| {
            let item = timeline_item(entry.clone(), read, &links, &next, previews);
            (timeline_item(entry.clone(), read, &links, bots, previews) != item).then_some(
                TimelineDiff::Set {
                    index: u32::try_from(index).unwrap_or(u32::MAX),
                    item,
                },
            )
        })
        .collect();
    *bots = next;
    if diffs.is_empty() && !header_changed {
        return None;
    }
    Some(Batch::Sent(send(sender, entries, diffs, view, None), false))
}
