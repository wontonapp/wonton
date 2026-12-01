//! 好友页的操作入口，只在这里解包 `FriendsAction`。

use std::sync::Arc;

use wonton_protocol::{CoreError, FriendsAction};

use super::FriendsLink;

impl FriendsLink {
    pub(crate) fn dispatch(self: &Arc<Self>, action: FriendsAction) -> Result<(), CoreError> {
        match action {
            FriendsAction::RefreshFriends => self.refresh(true),
            FriendsAction::AddFriend { user_id } => self.add(user_id),
            FriendsAction::ApproveFriendRequest { room_id } => self.approve(room_id),
            FriendsAction::RejectFriendRequest { room_id } => self.reject(room_id),
            FriendsAction::CancelFriendRequest { room_id } => self.cancel(room_id),
            FriendsAction::RemoveFriend { user_id } => self.remove(user_id),
            FriendsAction::BlockFriend { target, scope } => self.block(target, scope),
            FriendsAction::UnblockFriend { target, scope } => self.unblock(target, scope),
        }
        Ok(())
    }
}
