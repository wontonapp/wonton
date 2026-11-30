//! 壳那边时间线的菜单镜像：按增量跟着增删，并从里面按菜单项找消息。

use wonton_matrix::OwnedEventId;
use wonton_protocol::{MessageAction, TimelineContent, TimelineDiff, TimelineItem};

/// 壳那边的时间线里每一项的菜单，和壳的列表一一对应。
#[derive(Default)]
pub(crate) struct Menus {
    items: Vec<Entry>,
}

struct Entry {
    id: String,
    event_id: Option<String>,
    actions: Vec<MessageAction>,
    own: Option<bool>,
}

impl Entry {
    fn of(item: &TimelineItem) -> Self {
        let (event_id, actions) = match &item.content {
            TimelineContent::Message { message } => {
                (message.event_id.clone(), message.actions.clone())
            }
            _ => (None, Vec::new()),
        };
        Self {
            id: item.id.clone(),
            event_id,
            actions,
            own: match &item.content {
                TimelineContent::Message { message } => Some(message.is_own),
                _ => None,
            },
        }
    }
}

impl Menus {
    pub(super) fn apply(&mut self, diffs: &[TimelineDiff]) -> bool {
        let mut own_arrived = false;
        let items = &mut self.items;
        for diff in diffs {
            own_arrived |= match diff {
                TimelineDiff::Append { items } => items.iter().any(is_own_message),
                TimelineDiff::PushBack { item } => is_own_message(item),
                TimelineDiff::Insert { index, item } => {
                    is_own_message(item)
                        && items
                            .iter()
                            .rposition(|entry| entry.own.is_some())
                            .is_none_or(|last| *index as usize > last)
                }
                _ => false,
            };
            match diff {
                TimelineDiff::Append { items: more } => items.extend(more.iter().map(Entry::of)),
                TimelineDiff::Clear => items.clear(),
                TimelineDiff::PushFront { item } => items.insert(0, Entry::of(item)),
                TimelineDiff::PushBack { item } => items.push(Entry::of(item)),
                TimelineDiff::PopFront => {
                    if !items.is_empty() {
                        items.remove(0);
                    }
                }
                TimelineDiff::PopBack => {
                    items.pop();
                }
                TimelineDiff::Insert { index, item } => {
                    let at = (*index as usize).min(items.len());
                    items.insert(at, Entry::of(item));
                }
                TimelineDiff::Set { index, item } => {
                    if let Some(slot) = items.get_mut(*index as usize) {
                        *slot = Entry::of(item);
                    }
                }
                TimelineDiff::Remove { index } => {
                    if (*index as usize) < items.len() {
                        items.remove(*index as usize);
                    }
                }
                TimelineDiff::Truncate { length } => items.truncate(*length as usize),
                TimelineDiff::Reset { items: all } => *items = all.iter().map(Entry::of).collect(),
            }
        }
        own_arrived
    }

    /// 菜单里有 `wanted` 这一项的那条消息的事件 ID。
    pub(super) fn event_with(
        &self,
        item_id: &str,
        wanted: impl Fn(&MessageAction) -> bool,
    ) -> Option<OwnedEventId> {
        let entry = self.items.iter().find(|entry| entry.id == item_id)?;
        if !entry.actions.iter().any(wanted) {
            return None;
        }
        entry.event_id.as_deref()?.parse().ok()
    }

    /// 菜单里有 `Edit` 的那条消息的事件 ID 和现在的正文。
    pub(super) fn edit_of(&self, item_id: &str) -> Option<(OwnedEventId, String)> {
        let entry = self.items.iter().find(|entry| entry.id == item_id)?;
        let text = entry.actions.iter().find_map(|action| match action {
            MessageAction::Edit { text } => Some(text.clone()),
            _ => None,
        })?;
        Some((entry.event_id.as_deref()?.parse().ok()?, text))
    }
}

fn is_own_message(item: &TimelineItem) -> bool {
    matches!(&item.content, TimelineContent::Message { message } if message.is_own)
}
