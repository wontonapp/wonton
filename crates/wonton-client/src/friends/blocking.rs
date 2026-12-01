//! 屏蔽和解除屏蔽：邀请级写 Matrix 的屏蔽名单，整台服务器拉黑走核心。

use std::sync::Arc;

use wonton_protocol::{FriendBlockScope, FriendBlockTarget, FriendFailure};

use super::FriendsLink;

impl FriendsLink {
    pub(super) fn block(self: &Arc<Self>, target: FriendBlockTarget, scope: FriendBlockScope) {
        self.blocking(target, scope, true);
    }

    pub(super) fn unblock(self: &Arc<Self>, target: FriendBlockTarget, scope: FriendBlockScope) {
        self.blocking(target, scope, false);
    }

    pub(super) fn blocking(
        self: &Arc<Self>,
        target: FriendBlockTarget,
        scope: FriendBlockScope,
        blocked: bool,
    ) {
        let link = self.clone();
        self.spawn(async move {
            match (scope, &target) {
                (FriendBlockScope::Invitations, _) => {
                    let session = match link.chat.current() {
                        Ok(session) => session,
                        Err(_) => return link.fail_fixed(FriendFailure::Unauthorized),
                    };
                    let mut list = match session.blocked_list().await {
                        Ok(list) => list,
                        Err(error) => return link.fail(error),
                    };
                    match &target {
                        FriendBlockTarget::User { user_id } => match user_id.parse() {
                            Ok(id) if blocked => {
                                list.users.insert(id);
                            }
                            Ok(id) => {
                                list.users.remove(&id);
                            }
                            Err(_) => return link.fail_fixed(FriendFailure::InvalidUserId),
                        },
                        FriendBlockTarget::Server { server_name } => match server_name.parse() {
                            Ok(name) if blocked => {
                                list.servers.insert(name);
                            }
                            Ok(name) => {
                                list.servers.remove(&name);
                            }
                            Err(_) => return link.fail_fixed(FriendFailure::InvalidUserId),
                        },
                        FriendBlockTarget::Other => {
                            return link.fail_fixed(FriendFailure::Other);
                        }
                    }
                    match session.set_blocked_list(&list).await {
                        Ok(()) => link.refresh(true),
                        Err(error) => link.fail(error),
                    }
                }
                (FriendBlockScope::Federation, FriendBlockTarget::Server { server_name }) => {
                    let api = match link.api() {
                        Ok(api) => api,
                        Err(failure) => return link.fail_api(failure),
                    };
                    match api.set_block(server_name, blocked).await {
                        Ok(()) => link.refresh(true),
                        Err(failure) => link.fail_api(failure),
                    }
                }
                (FriendBlockScope::Federation, _) => link.fail_fixed(FriendFailure::Other),
                (FriendBlockScope::Other, _) => link.fail_fixed(FriendFailure::Other),
            }
        });
    }
}
