//! 首批、增量批和清空批：把 SDK 的增量折成增删交给壳。

use wonton_matrix::{ChatRoom, EntryKind, TimelineEntry, Vector, VectorDiff};
use wonton_protocol::{BackPagination, TimelineDiff, TimelineScroll};

use super::super::super::agent_run::BotsView;
use super::super::super::links::LinkTargets;
use super::super::super::menu::Outbox;
use super::super::super::previews::Previews;
use super::super::super::read_mark::ReadMark;
use super::super::super::view::{timeline_diff, timeline_item};
use super::super::forward::Batch;
use super::super::rebuild::move_read_mark;
use super::super::recompute::links_of;
#[cfg(feature = "test-hooks")]
use super::super::silent_clear::take_silent_clear;
use super::View;
use super::send::send;

/// 首批：整条时间线发出去，停在最新一条；壳把这个落点摆好之前不报到底。送回失败时返回 `None`。
#[allow(clippy::too_many_arguments)] // 一批要用的输入就是这些，再包一层结构体只是把参数搬个家。
pub(crate) async fn start_batch(
    room: &ChatRoom,
    entries: &Vector<TimelineEntry>,
    read: &ReadMark,
    links: &LinkTargets,
    sender: &Outbox,
    status: BackPagination,
    bots: &BotsView,
    previews: &Previews,
) -> Option<View> {
    let mut view = View {
        status,
        scroll: TimelineScroll::Bottom,
        unread: 0,
        sent_unread: 0,
        notice: None,
        call: false,
        sent_call: false,
        bots_in_room: None,
        sent_bots_in_room: None,
        unread_jump: None,
        read_item: None,
        unread_mentions: Vec::new(),
        dismissed_unread: false,
        dismissed_last: None,
    };
    view.refresh_unread(room, entries, bots).await;
    let anchor = entries.last().map(|entry| entry.id.clone());
    let reset = TimelineDiff::Reset {
        items: entries
            .iter()
            .map(|entry| timeline_item(entry.clone(), read, links, bots, previews))
            .collect(),
    };
    send(sender, entries, vec![reset], &mut view, anchor).ok()?;
    Some(view)
}

/// 一批增量：清空批折成增删，其余逐条翻译后发出。
#[allow(clippy::too_many_arguments)] // 一批要用的输入就是这些，再包一层结构体只是把参数搬个家。
pub(crate) fn apply(
    room: &ChatRoom,
    entries: &mut Vector<TimelineEntry>,
    read: &mut ReadMark,
    plugins: &crate::plugins::PluginsLink,
    sender: &Outbox,
    view: &mut View,
    bots: &BotsView,
    previews: &Previews,
    batch: Vec<VectorDiff<TimelineEntry>>,
) -> Batch {
    if batch.iter().any(|diff| matches!(diff, VectorDiff::Clear)) {
        // 测试钩子：这次清空不算 SDK 清空，只清自己的列表，不发 Clear 也不从缓存重建。留在时间线里
        // 缺着的缓存事件交给下方每秒的补检发现，走的就是活事件被丢掉的路径。
        #[cfg(feature = "test-hooks")]
        if take_silent_clear(room) {
            for diff in batch {
                diff.apply(entries);
            }
            return Batch::Sent(Ok(()), false);
        }
        return clear_batch(
            room,
            entries,
            batch,
            read,
            &links_of(plugins),
            sender,
            view,
            bots,
            previews,
        );
    }
    let links = LinkTargets::of(&plugins.view());
    let mut out = Vec::new();
    let mut arrived = Vec::new();
    for diff in batch {
        match &diff {
            VectorDiff::Insert { value, .. } | VectorDiff::Set { value, .. } => {
                if let EntryKind::Message(message) = &value.kind {
                    arrived.push(message.sender.to_string());
                }
            }
            _ => {}
        }
        out.push(timeline_diff(diff.clone(), read, &links, bots, previews));
        diff.apply(entries);
    }
    // 发消息的人不用再等 30 秒的正在输入超时。
    sender.live.typing.forget(&arrived);
    out.extend(move_read_mark(entries, read, &links, bots, previews));
    // 对账不放在每批之后：它会读一遍整个缓存，批多一点就把时间线的更新通道挤到跟不上（15 秒一次都嫌多）。
    Batch::Sent(send(sender, entries, out, view, None), false)
}

/// 这一批里有 Clear：SDK 重置时间线时会把重读的内容跟在同一批里发过来。把重读的结果折成最小的增删交给壳，
/// 不惊动它的清屏；开头的条目变了、或者一下子少了东西（同步从头来过）才返回 `None`，由调用方清空重建。
#[allow(clippy::too_many_arguments)] // 和 [`apply`] 一样，参数就是批处理要用的那几个。
pub(crate) fn clear_batch(
    room: &ChatRoom,
    entries: &mut Vector<TimelineEntry>,
    batch: Vec<VectorDiff<TimelineEntry>>,
    read: &mut ReadMark,
    links: &LinkTargets,
    sender: &Outbox,
    view: &mut View,
    bots: &BotsView,
    previews: &Previews,
) -> Batch {
    let replaced = reset_diffs(entries, &batch, read, links, bots, previews);
    // target 同 `log_rebuild`：清空原因按时间线模块记，不跟着这个文件走。
    tracing::info!(
        target: "wonton_client::chat::timeline",
        room_id = %room.room_id(),
        reason = "sdk-clear",
        silent = replaced.is_some(),
        "timeline got a Clear"
    );
    let Some(mut out) = replaced else {
        return Batch::Sent(
            send(sender, entries, vec![TimelineDiff::Clear], view, None),
            true,
        );
    };
    out.extend(move_read_mark(entries, read, links, bots, previews));
    Batch::Sent(send(sender, entries, out, view, None), false)
}

/// 把一次重置折成增删：返回 `Some` 时已经换上新的条目，`None` 表示这次重置动到了开头或丢了条目，要清空重建。
/// 广播频道跟不上时重发的就是同一批事件（只多不少、开头逐条相同），这样壳不会被清屏；同步从头来过时会从最新
/// 一段重来，开头对不上。
fn reset_diffs(
    entries: &mut Vector<TimelineEntry>,
    batch: &[VectorDiff<TimelineEntry>],
    read: &ReadMark,
    links: &LinkTargets,
    bots: &BotsView,
    previews: &Previews,
) -> Option<Vec<TimelineDiff>> {
    let mut replacement = entries.clone();
    for diff in batch {
        diff.clone().apply(&mut replacement);
    }
    let render = |items: &Vector<TimelineEntry>| {
        items
            .iter()
            .map(|entry| timeline_item(entry.clone(), read, links, bots, previews))
            .collect::<Vec<_>>()
    };
    let (old, new) = (render(entries), render(&replacement));
    let mut prefix = 0;
    while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
        prefix += 1;
    }
    if prefix == 0 || new.len() < old.len() {
        return None;
    }
    let mut suffix = 0;
    while suffix < old.len() - prefix
        && suffix < new.len() - prefix
        && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let mut out = Vec::new();
    for index in (prefix..old.len() - suffix).rev() {
        out.push(TimelineDiff::Remove {
            index: u32::try_from(index).unwrap_or(u32::MAX),
        });
    }
    for (offset, item) in new[prefix..new.len() - suffix].iter().enumerate() {
        out.push(TimelineDiff::Insert {
            index: u32::try_from(prefix + offset).unwrap_or(u32::MAX),
            item: item.clone(),
        });
    }
    *entries = replacement;
    Some(out)
}
