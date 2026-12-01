//! 整页取数：自己的资料、角色、成员和加入请求各有失败位置，只有最后发起的那次能写进页面。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_protocol::{FamilyAccess, FamilyFailure, FamilyProblem, MemberList};

use crate::plugins::api::READ_TIMEOUT;

use super::FamilyLink;
use super::rows::{apply_role_names, apply_roles, member_items, request_items};

impl FamilyLink {
    /// 取成员、角色、加入请求和自己的资料。`loading` 只在打开页面和手动刷新时翻开，轮询不翻。
    pub(super) fn refresh(self: &Arc<Self>, loading: bool) {
        let link = Arc::clone(self);
        self.spawn(async move {
            link.fetch(loading).await;
        });
    }

    async fn fetch(self: Arc<Self>, loading: bool) {
        let epoch = self.epoch.fetch_add(1, Ordering::SeqCst) + 1;
        let _guard = self.queue.lock().await;
        if loading {
            self.view.send_modify(|view| {
                view.members.loading = true;
                view.join_requests.loading = true;
            });
        }
        let access = self.access().await;
        let roles = self.fetch_roles().await;
        let members = self.members().await;
        let requests = self.requests().await;
        if self.epoch.load(Ordering::SeqCst) != epoch {
            return;
        }
        self.view.send_modify(|view| {
            view.members.loading = false;
            view.join_requests.loading = false;
            let access_problem = access.as_ref().err().cloned();
            match access {
                Ok(access) => {
                    view.access = access;
                    apply_roles(&mut view.members.members, &view.roles.roles);
                    apply_role_names(&mut view.join_requests.requests, &view.roles.roles);
                }
                // 自己的资料取不到更根本：成员和请求的结果不盖掉它。
                Err(problem) => view.members.problem = Some(problem),
            }
            view.roles.loading = false;
            match roles {
                Ok(list) => {
                    view.roles.roles = list.roles;
                    view.roles.default_invite_role = Some(list.default_invite_role);
                    view.roles.problem = None;
                    apply_roles(&mut view.members.members, &view.roles.roles);
                    apply_role_names(&mut view.join_requests.requests, &view.roles.roles);
                }
                Err(problem) if problem.reason == FamilyFailure::PermissionRequired => {
                    view.roles.problem = None;
                }
                Err(problem) => view.roles.problem = Some(problem),
            }
            match members {
                Ok(list) => {
                    view.members.members = member_items(list, &view.roles.roles);
                    if access_problem.is_none() {
                        view.members.problem = None;
                    }
                }
                // 取失败保留上次的列表，等恢复再换。
                Err(problem) => {
                    if access_problem.is_none() {
                        view.members.problem = Some(problem);
                    }
                }
            }
            match requests {
                Ok(list) => {
                    view.join_requests.requests = request_items(list, &view.roles.roles);
                    view.join_requests.problem = None;
                }
                Err(problem) => view.join_requests.problem = Some(problem),
            }
        });
    }

    async fn access(&self) -> Result<FamilyAccess, FamilyProblem> {
        let api = self.api()?;
        let me: wonton_protocol::Me = api
            .call(reqwest::Method::GET, &["me"], None::<&()>, READ_TIMEOUT)
            .await?;
        Ok(FamilyAccess {
            user_id: me.user_id,
            username: me.username,
            display_name: me.display_name,
            is_owner: me.is_owner,
            role_id: me.role_id,
            role_name: me.role_name,
            permissions: me.permissions,
        })
    }

    async fn members(&self) -> Result<MemberList, FamilyProblem> {
        let api = self.api()?;
        api.call(
            reqwest::Method::GET,
            &["members"],
            None::<&()>,
            READ_TIMEOUT,
        )
        .await
    }

    pub(super) async fn requests(&self) -> Result<wonton_protocol::JoinRequestList, FamilyProblem> {
        let api = self.api()?;
        api.call(
            reqwest::Method::GET,
            &["members", "join-requests"],
            None::<&()>,
            READ_TIMEOUT,
        )
        .await
    }
}
