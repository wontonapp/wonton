//! 加好友、同意、拒绝、取消、删除。

use std::future::Future;
use std::sync::Arc;

use url::Url;
use wonton_protocol::{FriendFailure, FriendProblem, FriendsState, MatrixTarget};

use crate::chat::matrix_target;

use super::FriendsLink;

impl FriendsLink {
    pub(super) fn add(self: &Arc<Self>, user_id: String) {
        let Some(user_id) = friend_user_id(&user_id) else {
            self.view.send_modify(|view| {
                view.state = FriendsState::Failed {
                    problem: FriendProblem {
                        reason: FriendFailure::InvalidUserId,
                        http_status: None,
                        matrix_errcode: None,
                        retry_after_ms: None,
                    },
                }
            });
            return;
        };
        let link = self.clone();
        self.spawn(async move {
            link.view
                .send_modify(|view| view.state = FriendsState::Loading);
            let session = match link.chat.current() {
                Ok(session) => session,
                Err(_) => return link.fail_fixed(FriendFailure::Unauthorized),
            };
            let parsed = match wonton_matrix::OwnedUserId::try_from(user_id.as_str()) {
                Ok(parsed) => parsed,
                Err(_) => return link.fail_fixed(FriendFailure::InvalidUserId),
            };
            match session.invite_friend(&parsed).await {
                Ok(_) => link.refresh(true),
                Err(error) => link.fail(error),
            }
        });
    }

    pub(super) fn approve(self: &Arc<Self>, room_id: String) {
        let link = self.clone();
        self.spawn(async move {
            link.view
                .send_modify(|view| view.state = FriendsState::Loading);
            let session = match link.chat.current() {
                Ok(session) => session,
                Err(_) => return link.fail_fixed(FriendFailure::Unauthorized),
            };
            let Ok(room) = wonton_matrix::OwnedRoomId::try_from(room_id.as_str()) else {
                return link.fail_fixed(FriendFailure::RequestNotFound);
            };
            let invite = session.friend_invite(&room).await.ok().flatten();
            if let Err(error) = session.accept_invite(&room).await {
                return link.fail(error);
            }
            if let Some(invite) = invite.filter(|invite| invite.friend)
                && link.uses_server()
                && let Ok(api) = link.api()
                && let Err(error) = api
                    .accept(invite.inviter.as_str(), invite.inviter_name.as_deref())
                    .await
            {
                return link.fail_api(error);
            }
            link.refresh(true);
        });
    }

    pub(super) fn reject(self: &Arc<Self>, room_id: String) {
        self.request(room_id, |session, room| async move {
            session.reject_invite(&room).await
        });
    }

    pub(super) fn cancel(self: &Arc<Self>, room_id: String) {
        self.request(room_id, |session, room| async move {
            session.cancel_friend_invite(&room).await
        });
    }

    pub(super) fn request<F, Fut>(self: &Arc<Self>, room_id: String, run: F)
    where
        F: FnOnce(Arc<wonton_matrix::MatrixSession>, wonton_matrix::OwnedRoomId) -> Fut
            + Send
            + 'static,
        Fut: Future<Output = Result<(), wonton_matrix::Error>> + Send,
    {
        let link = self.clone();
        self.spawn(async move {
            link.view
                .send_modify(|view| view.state = FriendsState::Loading);
            let session = match link.chat.current() {
                Ok(session) => session,
                Err(_) => return link.fail_fixed(FriendFailure::Unauthorized),
            };
            let Ok(room) = wonton_matrix::OwnedRoomId::try_from(room_id.as_str()) else {
                return link.fail_fixed(FriendFailure::RequestNotFound);
            };
            match run(session, room).await {
                Ok(()) => link.refresh(true),
                Err(error) => link.fail(error),
            }
        });
    }

    pub(super) fn remove(self: &Arc<Self>, user_id: String) {
        let link = self.clone();
        self.spawn(async move {
            if link.uses_server() {
                let api = match link.api() {
                    Ok(api) => api,
                    Err(failure) => return link.fail_api(failure),
                };
                match api.remove(&user_id).await {
                    Ok(()) => link.refresh(true),
                    Err(failure) => link.fail_api(failure),
                }
            } else {
                {
                    let mut local = link.local.lock().expect("friends local lock");
                    local.removed.insert(user_id.clone(), now_ms());
                    if let Err(error) = local.save(&link.dir) {
                        return link.fail_text(FriendFailure::Other, error.to_string());
                    }
                }
                link.refresh(true);
            }
        });
    }
}

/// 加好友的输入：完整用户 ID，或 matrix.to 的用户链接（含百分号转义，同 [`matrix_target`] 的解析）。
/// 归一成用户 ID；房间链接、普通网址和别的都不是用户，不收。完整校验仍由后面的用户 ID 解析做。
fn friend_user_id(input: &str) -> Option<String> {
    let input = input.trim();
    if let Ok(url) = Url::parse(input) {
        return match matrix_target(&url) {
            Some(MatrixTarget::User { user_id }) => Some(user_id),
            _ => None,
        };
    }
    (input.starts_with('@') && input.contains(':')).then(|| input.to_owned())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or_default()
}
