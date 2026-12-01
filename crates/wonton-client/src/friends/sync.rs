//! 一次同步的扫描：好友私聊里的邀请、已加入的好友、屏蔽名单。

use std::sync::Arc;

use futures_util::StreamExt;
use wonton_protocol::{
    FriendBlock, FriendBlockScope, FriendBlockTarget, FriendRequest, FriendRequestKind,
};

use super::api::Failure;

/// 一次同步里数出来的东西：请求、已加入的好友私聊、屏蔽名单。
pub(super) struct Sync {
    pub(super) incoming: Vec<FriendRequest>,
    pub(super) outgoing: Vec<FriendRequest>,
    pub(super) joined: Vec<(String, String, u64)>,
}

pub(super) async fn collect(session: &Arc<wonton_matrix::MatrixSession>) -> Result<Sync, Failure> {
    let mut rows = match session.rooms().await {
        Ok(stream) => Box::pin(stream),
        Err(error) => return Err(Failure::from_matrix(error)),
    };
    // 房间列表第一份快照可能是同步还没送房间时的空表：等到有一间房为止，最多几秒。
    // 直接拿第一份会让好友页在邀请方一侧长时间显示“还没有好友”。
    let rows = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        loop {
            match rows.next().await {
                Some(rows) if !rows.is_empty() => return rows,
                Some(_) => {}
                None => return Vec::new(),
            }
        }
    })
    .await
    .unwrap_or_default();
    tracing::debug!(rows = rows.len(), "friends sync scan");
    let mut sync = Sync {
        incoming: Vec::new(),
        outgoing: Vec::new(),
        joined: Vec::new(),
    };
    for row in rows.iter().filter(|row| {
        let keep = row.is_direct || row.is_friend;
        tracing::debug!(room = %row.room_id, direct = row.is_direct, friend = row.is_friend, membership = ?row.membership, "friends row {keep}");
        keep
    }) {
        match row.membership {
            wonton_matrix::Membership::Invited => {
                let Ok(Some(invite)) = session.friend_invite(&row.room_id).await else {
                    continue;
                };
                sync.incoming.push(FriendRequest {
                    room_id: invite.room_id.to_string(),
                    user_id: invite.inviter.to_string(),
                    display_name: invite.inviter_name,
                    kind: if invite.friend {
                        FriendRequestKind::Friend
                    } else if invite.bot_contact {
                        FriendRequestKind::BotContact
                    } else {
                        FriendRequestKind::DirectChat
                    },
                    invited_at_ms: invite.invited_at_ms,
                });
            }
            wonton_matrix::Membership::Joined => {
                let Ok(Some(chat)) = session.friend_chat(&row.room_id).await else {
                    tracing::debug!(room = %row.room_id, "friends chat skipped");
                    continue;
                };
                tracing::debug!(room = %row.room_id, peer = ?chat.peer, pending = ?chat.pending_invitee, "friends chat");
                if chat.friend
                    && let Some(peer) = chat.peer
                {
                    sync.joined.push((
                        peer.to_string(),
                        row.name.clone(),
                        chat.invited_at_ms,
                    ));
                }
                if chat.friend
                    && let Some(pending) = chat.pending_invitee
                {
                    sync.outgoing.push(FriendRequest {
                        room_id: chat.room_id.to_string(),
                        user_id: pending.to_string(),
                        display_name: chat.pending_invitee_name,
                        kind: FriendRequestKind::Friend,
                        invited_at_ms: chat.invited_at_ms,
                    });
                }
            }
            _ => {}
        }
    }
    Ok(sync)
}

pub(super) fn blocked_from(ignored: wonton_matrix::Blocked) -> Vec<FriendBlock> {
    let mut blocked = Vec::new();
    for user in ignored.users {
        blocked.push(FriendBlock {
            target: FriendBlockTarget::User {
                user_id: user.to_string(),
            },
            scope: FriendBlockScope::Invitations,
            blocked_at_ms: 0,
        });
    }
    for server in ignored.servers {
        blocked.push(FriendBlock {
            target: FriendBlockTarget::Server {
                server_name: server.to_string(),
            },
            scope: FriendBlockScope::Invitations,
            blocked_at_ms: 0,
        });
    }
    blocked
}
