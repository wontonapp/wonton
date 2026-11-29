//! 输入框里的 @ 候选。

use wonton_protocol::ComposerMention;

use super::ComposerLink;

impl ComposerLink {
    /// 换掉一个房间的 @ 候选；和现有的不一样才推给壳。不存盘，重启后由聊天那边重新算。
    pub(crate) fn set_mentions(&self, room: &str, candidates: Vec<ComposerMention>) {
        let mut inner = self.lock();
        if inner.mentions.get(room) == Some(&candidates) {
            return;
        }
        if candidates.is_empty() {
            inner.mentions.remove(room);
        } else {
            inner.mentions.insert(room.to_owned(), candidates);
        }
        Self::publish(&inner, room);
    }
}
