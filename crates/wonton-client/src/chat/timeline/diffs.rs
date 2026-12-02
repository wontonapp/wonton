//! 时间线的批次与条目：发给壳的 [`View`] 外壳状态，SDK 增量折成增删的翻译，以及首批、插件重画、旁聊和送出。

use wonton_protocol::{BackPagination, KeyNotice, TimelineScroll, UnreadJump};

mod batch;
mod relink;
mod send;
mod side_chat;
mod unread;

pub(super) use batch::{apply, start_batch};
#[cfg(test)]
pub(super) use relink::relinked;
pub(super) use relink::relinked_batch;
pub(crate) use send::send;
pub(super) use side_chat::side_chat_batch;

/// 每一批随增量带出去的外壳状态：翻页状态、壳报告的滚动位置、未读数。位置只在壳报告到底时变成
/// [`TimelineScroll::Bottom`]，未读数从那一刻起不再算数（到底了就是 0）。
pub(crate) struct View {
    pub(super) status: BackPagination,
    pub(super) scroll: TimelineScroll,
    pub(super) unread: u32,
    /// 上一批送出去的未读数：同步之后未读数变了才补发一批，一样的数字不重复发。
    pub(super) sent_unread: u32,
    /// 上一批送出去的加密入口：加密状态变了时入口跟着变才补发一批，没变不重复发。
    pub(super) notice: Option<KeyNotice>,
    /// 房间里有没有人在通话（`m.call.member`），和上一批送出去的：变了补发一批（ADR-0096）。
    pub(super) call: bool,
    pub(super) sent_call: bool,
    /// 群里在场的 AI（本账号认识的 Bot 里在房间成员中的），和上一批送出去的：变了补发一批。
    /// 私聊里 Bot 本来就在顶栏，壳不消费这个字段。
    bots_in_room: Option<Vec<String>>,
    sent_bots_in_room: Option<Vec<String>>,
    /// 右上角“回到最早未读”的胶囊（ADR-0121）。锚点在首批冻结，标记已读不动它。
    pub(super) unread_jump: Option<UnreadJump>,
    /// 读位置的事件 ID；首批取一次，之后不跟着回执走。
    read_item: Option<String>,
    /// 未读里提到我的条目，按时间顺序；`send` 按已跳过的 @ 过滤出第一条。
    unread_mentions: Vec<String>,
    /// 锚点已经看见或跳过了：当前未读块不再出胶囊。
    pub(super) dismissed_unread: bool,
    /// 收胶囊时最新一条的条目 ID；之后有新消息就重新出胶囊（ADR-0121 §4）。
    dismissed_last: Option<String>,
}
