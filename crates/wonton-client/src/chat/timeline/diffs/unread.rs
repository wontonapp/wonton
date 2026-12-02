//! 未读数、通话和在场 AI 的重算，以及“回到最早未读”胶囊的锚点。

use wonton_matrix::{ChatRoom, EntryKind, TimelineEntry, Vector};
use wonton_protocol::{TimelineContent, TimelineDiff, UnreadJump, UnreadJumpState};

use super::super::super::agent_run::BotsView;
use super::super::recompute::room_bots;
use super::View;

impl View {
    pub(crate) async fn refresh_unread(
        &mut self,
        room: &ChatRoom,
        entries: &Vector<TimelineEntry>,
        bots: &BotsView,
    ) {
        if unread_rearmed(
            self.dismissed_unread,
            self.dismissed_last.as_deref(),
            entries.last().map(|entry| entry.id.as_str()),
        ) {
            self.dismissed_unread = false;
            self.read_item = None;
        }
        self.unread = u32::try_from(room.unread_messages().await).unwrap_or(u32::MAX);
        self.call = room.call_active();
        self.bots_in_room = room_bots(room.are_members_synced(), bots, || room.member_user_ids());
        self.unread_jump = self.unread_jump(room, entries).await;
    }

    /// 按本会话冻结的读位置算胶囊。读位置不在这一批里时锚点留空，壳只画胶囊、点跳再让跳转状态机分页。
    async fn unread_jump(
        &mut self,
        room: &ChatRoom,
        entries: &Vector<TimelineEntry>,
    ) -> Option<UnreadJump> {
        if self.dismissed_unread {
            return None;
        }
        if self.read_item.is_none() {
            self.read_item = room.read_position().await.map(|id| id.to_string());
        }
        self.unread_mentions.clear();
        let Some(read_item) = self.read_item.as_deref() else {
            let count = u32::try_from(room.unread_messages().await).unwrap_or(u32::MAX);
            let mentions = u32::try_from(room.unread_mentions()).unwrap_or(u32::MAX);
            if count == 0 && mentions == 0 {
                return None;
            }
            return Some(UnreadJump {
                anchor_item_id: None,
                count: count.max(mentions),
                mentions,
                first_mention_item_id: None,
                state: UnreadJumpState::Idle,
            });
        };
        let Some(index) = entries.iter().position(|entry| match &entry.kind {
            EntryKind::Message(message) => message
                .event_id
                .as_ref()
                .is_some_and(|id| id.as_str() == read_item),
            _ => false,
        }) else {
            let count = u32::try_from(room.unread_messages().await).unwrap_or(u32::MAX);
            let mentions = u32::try_from(room.unread_mentions()).unwrap_or(u32::MAX);
            if count == 0 && mentions == 0 {
                return None;
            }
            return Some(UnreadJump {
                anchor_item_id: None,
                count: count.max(mentions),
                mentions,
                first_mention_item_id: None,
                state: UnreadJumpState::Idle,
            });
        };
        let mut anchor = None;
        let mut count = 0_u32;
        let mut mentions = 0_u32;
        for entry in entries.iter().skip(index + 1) {
            let EntryKind::Message(message) = &entry.kind else {
                continue;
            };
            anchor.get_or_insert_with(|| entry.id.clone());
            count = count.saturating_add(1);
            if message.mentions_me {
                mentions = mentions.saturating_add(1);
                self.unread_mentions.push(entry.id.clone());
            }
        }
        let anchor = anchor?;
        Some(UnreadJump {
            anchor_item_id: Some(anchor),
            count,
            mentions,
            first_mention_item_id: None,
            state: UnreadJumpState::Idle,
        })
    }

    /// 在场的 AI 变了没有（和上一批送出去的比）。
    pub(crate) fn bots_changed(&self) -> bool {
        self.bots_in_room != self.sent_bots_in_room
    }
}

/// 把本批里的锚点条打上“以下是新消息”；锚点不在这一批里时由下一批补。
pub(super) fn mark_unread_anchor(diffs: &mut [TimelineDiff], anchor: Option<&str>) {
    let Some(anchor) = anchor else {
        return;
    };
    for diff in diffs {
        let mut items = Vec::new();
        match diff {
            TimelineDiff::Append { items: appended } | TimelineDiff::Reset { items: appended } => {
                items.extend(appended.iter_mut())
            }
            TimelineDiff::PushFront { item }
            | TimelineDiff::PushBack { item }
            | TimelineDiff::Insert { item, .. }
            | TimelineDiff::Set { item, .. } => items.push(item),
            _ => {}
        }
        for item in items {
            if item.id == anchor {
                match &mut item.content {
                    TimelineContent::Message { message } => message.unread_anchor = true,
                    TimelineContent::AgentRun { unread_anchor, .. } => *unread_anchor = true,
                    _ => {}
                }
            }
        }
    }
}

/// 胶囊收掉后又来了新消息：重新出胶囊，锚点按新的未读块重算（ADR-0121 §4）。
fn unread_rearmed(
    dismissed: bool,
    dismissed_last: Option<&str>,
    current_last: Option<&str>,
) -> bool {
    dismissed && current_last != dismissed_last
}

#[cfg(test)]
mod tests {
    use super::unread_rearmed;

    #[test]
    fn new_messages_rearm_a_dismissed_capsule() {
        assert!(!unread_rearmed(false, Some("b"), Some("c")));
        assert!(!unread_rearmed(true, Some("b"), Some("b")));
        assert!(unread_rearmed(true, Some("b"), Some("c")));
        assert!(unread_rearmed(true, Some("b"), None));
    }
}
