//! 把待发消息交给发送队列：点发送、推送回信、重试和撤回，以及叫醒房间的发送任务。

use std::sync::Arc;

use tokio::sync::Notify;
use wonton_l10n::l10n;
use wonton_protocol::{AttachmentState, CoreError};

use super::state::Outgoing;
use super::validate::{invalid, now_ms, outgoing_not_found, random_hex};
use super::{ComposerLink, sender};
use crate::l10n::{CATALOG, language};

impl ComposerLink {
    pub(crate) fn send(
        self: &Arc<Self>,
        room: &str,
        body: &str,
        reply_to: Option<String>,
        mentions: &[String],
    ) -> Result<(), CoreError> {
        {
            let inner = self.lock();
            let tray = inner.state.rooms.get(room).map(|room| room.tray.as_slice());
            if body.trim().is_empty() && tray.unwrap_or_default().is_empty() {
                return Err(invalid(l10n!(CATALOG, language(), "chat-empty-message")));
            }
        }
        self.reject_if_failed(room)?;
        self.uplink.check_send(room, reply_to.as_deref())?;
        let ((), saved) = self.change(room, |state| {
            let room = state.rooms.entry(room.to_owned()).or_default();
            let group = random_hex();
            room.outgoing.push(Outgoing {
                id: format!("outgoing-{group}"),
                group,
                body: body.trim().to_owned(),
                mentions: mentions.to_vec(),
                reply_to,
                prepared_reply: None,
                items: std::mem::take(&mut room.tray),
                timestamp_ms: now_ms(),
                handed: 0,
                failure: None,
            });
        });
        saved?;
        self.uplink.forget_draft(room, body);
        self.kick(room);
        Ok(())
    }

    /// 通知只能发文字，不能消耗同一房间正在编辑的草稿或附件区。
    pub(crate) fn send_push_reply(
        self: &Arc<Self>,
        room: &str,
        body: &str,
        reply: wonton_matrix::PreparedReply,
    ) -> Result<(), CoreError> {
        self.uplink.check_send(room, None)?;
        let ((), saved) = self.change(room, |state| {
            let group = random_hex();
            state
                .rooms
                .entry(room.to_owned())
                .or_default()
                .outgoing
                .push(Outgoing {
                    id: format!("outgoing-{group}"),
                    group,
                    body: body.trim().to_owned(),
                    mentions: Vec::new(),
                    reply_to: None,
                    prepared_reply: Some(reply),
                    items: Vec::new(),
                    timestamp_ms: now_ms(),
                    handed: 0,
                    failure: None,
                });
        });
        saved?;
        self.kick(room);
        Ok(())
    }

    pub(crate) async fn wait_for_handover(&self, room: &str) {
        let mut view = self.subscribe(room);
        let _ = view
            .wait_for(|view| {
                view.outgoing.is_empty()
                    || view.outgoing.iter().any(|outgoing| {
                        matches!(outgoing.state, wonton_protocol::SendState::Failed { .. })
                    })
            })
            .await;
    }

    pub(crate) fn retry_outgoing(self: &Arc<Self>, room: &str, id: &str) -> Result<(), CoreError> {
        let failed_items = {
            let inner = self.lock();
            let outgoing = inner
                .state
                .rooms
                .get(room)
                .and_then(|room| room.outgoing.iter().find(|outgoing| outgoing.id == id))
                .ok_or_else(outgoing_not_found)?;
            if outgoing.failure.is_none() {
                return Ok(());
            }
            outgoing
                .items
                .iter()
                .filter(|item| matches!(item.state, AttachmentState::Failed { .. }))
                .map(|item| item.id.clone())
                .collect::<Vec<_>>()
        };
        for item in failed_items {
            self.restart(room, &item);
        }
        self.record(room, |state| {
            if let Some(outgoing) = state.outgoing_mut(room, id) {
                outgoing.failure = None;
            }
        });
        self.kick(room);
        Ok(())
    }

    pub(crate) fn cancel_outgoing(self: &Arc<Self>, room: &str, id: &str) -> Result<(), CoreError> {
        let saved = {
            let mut inner = self.lock();
            if inner.handing.contains(id) {
                return Err(outgoing_not_found());
            }
            let list = inner
                .state
                .rooms
                .get_mut(room)
                .map(|room| &mut room.outgoing)
                .ok_or_else(outgoing_not_found)?;
            let position = list
                .iter()
                .position(|outgoing| outgoing.id == id)
                .ok_or_else(outgoing_not_found)?;
            let outgoing = list.remove(position);
            for item in &outgoing.items {
                self.discard(&mut inner, item);
            }
            inner.state.prune(room);
            let saved = self.disk.save(&inner.state);
            Self::publish(&inner, room);
            saved
        };
        self.kick(room);
        saved
    }

    /// 叫醒这个房间的发送任务，没在跑就开一个。
    pub(super) fn kick(self: &Arc<Self>, room: &str) {
        let mut inner = self.lock();
        if let Some(notify) = inner.senders.get(room) {
            notify.notify_one();
            return;
        }
        let has_outgoing = inner
            .state
            .rooms
            .get(room)
            .is_some_and(|room| !room.outgoing.is_empty());
        if !has_outgoing {
            return;
        }
        let notify = Arc::new(Notify::new());
        inner.senders.insert(room.to_owned(), notify.clone());
        self.runtime
            .spawn(sender::run(Arc::downgrade(self), room.to_owned(), notify));
    }
}
