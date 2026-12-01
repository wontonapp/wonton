//! 取好友页的完整 ViewModel：本机清单或核心名单，加上邀请和屏蔽名单。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_protocol::{
    FriendBlock, FriendBlockScope, FriendBlockTarget, FriendRow, FriendsList, FriendsState,
    FriendsViewModel, PublicReach,
};

use super::FriendsLink;
use super::api::Failure;
use super::sync::{blocked_from, collect};

impl FriendsLink {
    pub(super) fn refresh(self: &Arc<Self>, mark_loading: bool) {
        let link = self.clone();
        self.spawn(async move { link.fetch(mark_loading).await });
    }

    /// 取当前账号的完整状态。有自家服务器时名单在服务器，外部账号在本机。
    async fn fetch(self: Arc<Self>, mark_loading: bool) {
        let _guard = self.queue.lock().await;
        if mark_loading {
            self.view
                .send_modify(|view| view.state = FriendsState::Loading);
        }
        let outcome = self.assemble().await;
        match outcome {
            Ok(view) => {
                self.listed.store(true, Ordering::SeqCst);
                self.view.send_modify(|current| *current = view);
            }
            Err(problem) => {
                tracing::debug!(reason = %problem.message, "friends list unavailable");
                self.view.send_modify(|view| {
                    view.state = FriendsState::Failed {
                        problem: problem.problem,
                    }
                });
            }
        }
    }

    async fn assemble(&self) -> Result<FriendsViewModel, Failure> {
        // 已知隧道不通就立刻失败，不等 Matrix 扫描（它经代理且默认无限重试）和 30 秒超时。
        if let Some(reason) = self.home.tunnel_outage() {
            return Err(Failure::transport(reason));
        }
        let session = self
            .chat
            .current()
            .map_err(|_| Failure::unauthorized("friends-not-signed-in"))?;
        let mut sync = collect(&session).await?;
        let ignored = session.blocked_list().await.map_err(Failure::from_matrix)?;

        tracing::debug!(
            server = self.uses_server(),
            joined = sync.joined.len(),
            "friends assemble"
        );
        let mut friends = Vec::new();
        let mut federation_blocked = Vec::new();
        let mut can_block_federation = false;
        if self.uses_server() {
            let view = self.server_view(&sync.joined).await?;
            can_block_federation = view.can_block_federation;
            federation_blocked = view.blocked_servers;
            for row in view.friends {
                friends.push(FriendRow {
                    display_name: row
                        .display_name
                        .or_else(|| name_of(&sync.joined, &row.user_id)),
                    ..row
                });
            }
        } else {
            let local = self.local.lock().expect("friends local lock");
            for (user_id, name, invited_at_ms) in sync.joined.drain(..) {
                if local
                    .removed
                    .get(&user_id)
                    .is_some_and(|removed_at_ms| invited_at_ms <= *removed_at_ms)
                {
                    continue;
                }
                friends.push(FriendRow {
                    display_name: Some(name),
                    role_id: wonton_protocol::DEFAULT_INVITE_ROLE.to_owned(),
                    user_id,
                    shared_plugins: Vec::new(),
                    last_opened_share_at_ms: None,
                });
            }
        }
        friends.sort_by(|a, b| a.user_id.cmp(&b.user_id));
        sync.incoming
            .sort_by_key(|request| std::cmp::Reverse(request.invited_at_ms));
        sync.outgoing
            .sort_by_key(|request| std::cmp::Reverse(request.invited_at_ms));

        let mut blocked = blocked_from(ignored);
        if can_block_federation {
            for server in federation_blocked {
                blocked.push(FriendBlock {
                    target: FriendBlockTarget::Server {
                        server_name: server,
                    },
                    scope: FriendBlockScope::Federation,
                    blocked_at_ms: 0,
                });
            }
        }
        Ok(FriendsViewModel {
            state: FriendsState::Ready,
            friends,
            incoming: sync.incoming,
            outgoing: sync.outgoing,
            blocked,
            can_block_federation,
            // 名单组装好后取一次总开关状态；只是页面顶上的一条辅助提示，挂了不弄失败名单。
            public_access_off: self.public_access_off().await,
            my_link: Some(format!("https://matrix.to/#/{}", session.user_id())),
        })
    }

    /// 公网访问总开关关着就是“别的服务器上的好友暂时联系不到这台”（ADR-0090 第 2 节）。
    /// clients 接口只认主人：外部账号和家人不发这条请求；核心没这条路由（旧版本）、
    /// 或者传输失败，都按没关处理——好友页不因这条辅助状态失败，只少挂一条提示。
    async fn public_access_off(&self) -> bool {
        if !self.uses_server() {
            return false;
        }
        let reach = async {
            let api = self.api()?;
            api.public_reach().await
        }
        .await;
        match reach {
            Ok(reach) => reach == PublicReach::PublicAccessOff,
            Err(error) => {
                tracing::debug!(reason = %error.message, "friends public reach unavailable");
                false
            }
        }
    }

    /// 名单在服务器上时：取列表，并把同意过但没记上的补记（删掉的墓碑不补）。
    async fn server_view(&self, joined: &[(String, String, u64)]) -> Result<FriendsList, Failure> {
        let first = self.api()?.list().await?;
        self.server_scope.store(first.owner_scope, Ordering::SeqCst);
        tracing::debug!(
            friends = first.friends.len(),
            removed = first.removed.len(),
            joined = joined.len(),
            "friends server view"
        );
        for (user_id, name, invited_at_ms) in joined {
            let still_removed = first
                .removed
                .iter()
                .find(|removed| &removed.user_id == user_id)
                .is_some_and(|removed| *invited_at_ms <= removed.removed_at_ms);
            if !first.friends.iter().any(|row| &row.user_id == user_id) && !still_removed {
                self.api()?.accept(user_id, Some(name)).await?;
            }
        }
        if joined.is_empty() {
            Ok(first)
        } else {
            let again = self.api()?.list().await?;
            tracing::debug!(friends = again.friends.len(), "friends server view again");
            Ok(again)
        }
    }
}

fn name_of(joined: &[(String, String, u64)], user_id: &str) -> Option<String> {
    joined
        .iter()
        .find(|(id, _, _)| id == user_id)
        .map(|(_, name, _)| name.clone())
}
