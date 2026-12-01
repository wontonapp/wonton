//! 操作分发：成员、加入请求和角色操作各自分派，角色操作由角色页认领。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_protocol::{CoreError, FamilyAction};

use super::FamilyLink;

impl FamilyLink {
    pub(crate) fn dispatch(self: &Arc<Self>, action: FamilyAction) -> Result<(), CoreError> {
        match action {
            FamilyAction::RefreshFamily => {
                self.live.store(true, Ordering::SeqCst);
                self.ensure_following();
                self.refresh(true);
            }
            FamilyAction::LeaveFamily => self.live.store(false, Ordering::SeqCst),
            FamilyAction::RefreshRoles => self.refresh_roles(),
            FamilyAction::InviteMember {
                display_name,
                username,
                private_bot,
                role_id,
            } => self.invite(display_name, username, private_bot, role_id),
            FamilyAction::ResendMemberCode { username } => self.code(username, false),
            FamilyAction::RevokeMemberCode { username } => self.code(username, true),
            FamilyAction::RemoveMember {
                username,
                delete_home,
                keep_bot_data,
            } => self.remove(username, delete_home, keep_bot_data),
            FamilyAction::DismissMemberInvite => {
                self.view.send_modify(|view| view.invite = None);
            }
            FamilyAction::RefreshJoinRequests => self.refresh_requests(true),
            FamilyAction::ApproveJoinRequest { id } => self.decide_request(id, true),
            FamilyAction::RejectJoinRequest { id } => self.decide_request(id, false),
            action => {
                if let Some(request) = self.roles_action(action) {
                    self.mutate(request);
                }
            }
        }
        Ok(())
    }
}
