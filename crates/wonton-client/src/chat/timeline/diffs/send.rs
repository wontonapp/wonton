//! 一批送出前的收尾：胶囊的 @ 与状态、未读锚点、送出去的快照，最后交给 `Outbox`。

use wonton_matrix::{TimelineEntry, Vector};
use wonton_protocol::{TimelineDiff, TimelineScroll, TimelineViewport};

use super::super::super::menu::Outbox;
use super::View;
use super::unread::mark_unread_anchor;

impl View {
    fn viewport(&self) -> TimelineViewport {
        match self.scroll {
            TimelineScroll::Bottom => TimelineViewport::Bottom,
            TimelineScroll::Away => TimelineViewport::Away {
                new_messages: self.unread,
            },
        }
    }
}

pub(crate) fn send(
    sender: &Outbox,
    entries: &Vector<TimelineEntry>,
    mut diffs: Vec<TimelineDiff>,
    view: &mut View,
    anchor: Option<String>,
) -> Result<(), ()> {
    // 要跳的原消息可能刚随这一批进来。
    sender.live.jumps.progress(entries);
    sender.live.jumps.set_read_item(view.read_item.clone());
    // 胶囊的 @ 只算还没跳过的那条；状态跟跳转机走（Loading / 带原因的 Unavailable）。
    let seen = sender.live.jumps.seen_mentions();
    if let Some(jump) = &mut view.unread_jump {
        jump.mentions = u32::try_from(
            view.unread_mentions
                .iter()
                .filter(|item_id| !seen.contains(*item_id))
                .count(),
        )
        .unwrap_or(u32::MAX);
        jump.first_mention_item_id = view
            .unread_mentions
            .iter()
            .find(|item_id| !seen.contains(*item_id))
            .cloned();
        jump.state = sender.live.jumps.unread_state();
    }
    if sender.live.jumps.take_dismiss_unread() {
        view.unread_jump = None;
        view.dismissed_unread = true;
        view.dismissed_last = entries.last().map(|entry| entry.id.clone());
    }
    let unread_anchor = view
        .unread_jump
        .as_ref()
        .and_then(|jump| jump.anchor_item_id.as_deref());
    mark_unread_anchor(&mut diffs, unread_anchor);
    view.sent_unread = view.unread;
    view.notice = sender.key_notice(entries);
    view.sent_call = view.call;
    view.sent_bots_in_room = view.bots_in_room.clone();
    sender.send(
        entries,
        diffs,
        view.status,
        view.viewport(),
        anchor,
        view.call,
        view.bots_in_room.clone(),
        view.unread_jump.clone(),
    )
}
