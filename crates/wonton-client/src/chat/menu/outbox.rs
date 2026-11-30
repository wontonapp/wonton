//! 时间线订阅发增量的出口，先应用到菜单上，再带上房间面板和通话等外壳状态。

use std::sync::{Arc, Mutex};

use super::super::jump::Live;
use super::super::{Runs, lock};
use super::Menus;
use tokio::sync::mpsc;
use tokio::sync::watch;
use wonton_matrix::{EntryKind, MessageBody, OwnedRoomId, TimelineEntry, Vector};
use wonton_protocol::{
    BackPagination, ChatViewModel, ConfirmationView, KeyNotice, TimelineDiff, TimelineUpdate,
    TimelineViewport, UnreadJump,
};

/// 时间线订阅发增量的出口：发给壳之前先应用到菜单上，再带上房间面板的当前视图（ADR-0052）、加密入口、
/// 显示在这个房间的确认卡片（ADR-0016），以及顶栏的 widget 入口和有没有人在通话（ADR-0096）、正在输入和
/// 跳转的进展（ADR-0109）。
pub(in crate::chat) struct Outbox {
    sender: mpsc::UnboundedSender<TimelineUpdate>,
    menus: Arc<Mutex<Menus>>,
    room_view: watch::Receiver<Option<Arc<crate::pages::RoomPanelView>>>,
    chat: watch::Receiver<ChatViewModel>,
    room_id: OwnedRoomId,
    confirmations: watch::Receiver<Arc<Vec<ConfirmationView>>>,
    /// 旁聊订阅的头部（ADR-0093 §5）：每批都带上现在的；主对话是空的。
    side_chat: Mutex<Option<wonton_protocol::SideChatCard>>,
    /// 壳那边的列表，给每条消息填组内位置（ADR-0109）。
    runs: Mutex<Runs>,
    /// 正在输入、命令表和跳转的栈（ADR-0109 §4、§8）。
    pub(in crate::chat) live: Arc<Live>,
}

impl Outbox {
    #[allow(clippy::too_many_arguments)] // 一批要用的部件就是这些，再包一层结构体只是把参数搬个家。
    pub(in crate::chat) fn new(
        sender: mpsc::UnboundedSender<TimelineUpdate>,
        menus: Arc<Mutex<Menus>>,
        room_view: watch::Receiver<Option<Arc<crate::pages::RoomPanelView>>>,
        chat: watch::Receiver<ChatViewModel>,
        room_id: OwnedRoomId,
        confirmations: watch::Receiver<Arc<Vec<ConfirmationView>>>,
        live: Arc<Live>,
    ) -> Self {
        Self {
            sender,
            menus,
            room_view,
            chat,
            room_id,
            confirmations,
            side_chat: Mutex::new(None),
            runs: Mutex::default(),
            live,
        }
    }

    /// 换上新的旁聊头部，返回变了没有。
    pub(in crate::chat) fn set_side_chat(
        &self,
        card: Option<wonton_protocol::SideChatCard>,
    ) -> bool {
        let mut current = lock(&self.side_chat);
        if *current == card {
            return false;
        }
        *current = card;
        true
    }

    /// 这一批之后该显示的加密入口。`entries` 是壳那边的整条时间线：只要还有解不开的消息，就看本设备缺的是哪条路。
    pub(in crate::chat) fn key_notice(&self, entries: &Vector<TimelineEntry>) -> Option<KeyNotice> {
        let has_undecryptable = entries.iter().any(|entry| {
            matches!(&entry.kind, EntryKind::Message(message)
                if message.body == MessageBody::Undecryptable)
        });
        super::super::view::key_notice(&self.chat.borrow().encryption, has_undecryptable)
    }

    /// 显示在这个房间的确认卡片：`origin.room_id` 是这个房间的（话题发起的也算），等回答的，
    /// 加上这个进程里看着结束的。每批都给当前的列表；时间线的 AgentRun 条目也从这里读等回答的卡片。
    pub(in crate::chat) fn confirmations(&self) -> Vec<ConfirmationView> {
        self.confirmations
            .borrow()
            .iter()
            .filter(|view| {
                view.card
                    .origin
                    .as_ref()
                    .is_some_and(|origin| origin.room_id == self.room_id.as_str())
            })
            .cloned()
            .collect()
    }

    /// 一批要带的外壳状态就是这些（时间线条目、增量、翻页状态、落点、通话、在场的 AI），再包一层结构体
    /// 只是给参数搬个家，和 [`super::super::timeline::send`] 一样豁免参数个数。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::chat) fn send(
        &self,
        entries: &Vector<TimelineEntry>,
        mut diffs: Vec<TimelineDiff>,
        back_pagination: BackPagination,
        viewport: TimelineViewport,
        anchor: Option<String>,
        call_active: bool,
        room_bots: Option<Vec<String>>,
        unread_jump: Option<UnreadJump>,
    ) -> Result<(), ()> {
        lock(&self.runs).apply(&mut diffs);
        let scroll_to_bottom = lock(&self.menus).apply(&diffs) || self.live.jumps.take_bottom();
        let room_view = self
            .room_view
            .borrow()
            .clone()
            .filter(|view| view.room_id == self.room_id);
        let (panel, panel_selected, widgets) = match room_view {
            Some(view) => (
                view.panel.clone(),
                view.selected.clone(),
                view.widgets.clone(),
            ),
            None => (Vec::new(), None, Vec::new()),
        };
        let key_notice = self.key_notice(entries);
        let confirmations = self.confirmations();
        let (commands, omitted) = self.live.tables.values();
        self.sender
            .send(TimelineUpdate {
                unread_jump,
                diffs,
                back_pagination,
                viewport,
                scroll_to_bottom,
                anchor,
                panel,
                panel_selected,
                key_notice,
                confirmations,
                side_chat: lock(&self.side_chat).clone(),
                widgets,
                call_active,
                room_bots,
                typing: self.live.typing.names(),
                commands,
                commands_omitted: omitted,
                focus: self.live.jumps.take_focus(),
                jump: self.live.jumps.state(),
                back_to: self.live.jumps.back(),
                editing: self.live.edit.card(),
                focus_revision: self.live.jumps.revision(),
            })
            .map_err(|_| ())
    }

    pub(in crate::chat) async fn closed(&self) {
        self.sender.closed().await;
    }
}
