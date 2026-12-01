//! 成员操作：邀请并给出配对码、重发或作废码、移除。

use std::sync::Arc;

use wonton_protocol::{
    FamilyProblem, Member, MemberInvite, MemberInviteView, MemberPairingCode, MemberRemoval,
};

use crate::plugins::api::READ_TIMEOUT;

use super::FamilyLink;
use super::api::REMOVE_TIMEOUT;

impl FamilyLink {
    pub(super) fn invite(
        self: &Arc<Self>,
        display_name: String,
        username: Option<String>,
        private_bot: bool,
        role_id: Option<String>,
    ) {
        let link = Arc::clone(self);
        self.spawn(async move {
            let chooses_role = link.view.borrow().access.chooses_role();
            let role_id = chooses_role.then_some(role_id).flatten();
            let invite = MemberInvite {
                display_name,
                username,
                private_bot,
                role_id,
            };
            let done = async {
                let api = link.api()?;
                let member: Member = api
                    .call(
                        reqwest::Method::POST,
                        &["members"],
                        Some(&invite),
                        READ_TIMEOUT,
                    )
                    .await?;
                let code: MemberPairingCode = api
                    .call(
                        reqwest::Method::POST,
                        &["members", &member.username, "pairing-code"],
                        None::<&()>,
                        READ_TIMEOUT,
                    )
                    .await?;
                Ok::<_, FamilyProblem>((member, code))
            }
            .await;
            match done {
                Ok((member, code)) => {
                    link.view.send_modify(|view| {
                        view.invite = Some(MemberInviteView {
                            username: member.username,
                            display_name: member.display_name,
                            code: code.code,
                            expires_at_ms: code.expires_at_ms,
                        });
                    });
                    link.refresh(false);
                }
                Err(problem) => link
                    .view
                    .send_modify(|view| view.members.problem = Some(problem)),
            }
        });
    }

    /// 重发（`revoke` 为假）或作废（为真）这个人的码。
    pub(super) fn code(self: &Arc<Self>, username: String, revoke: bool) {
        let link = Arc::clone(self);
        self.spawn(async move {
            let done = async {
                let api = link.api()?;
                if revoke {
                    api.call_empty(
                        reqwest::Method::DELETE,
                        &["members", &username, "pairing-code"],
                        None::<&()>,
                        READ_TIMEOUT,
                    )
                    .await?;
                    Ok::<_, FamilyProblem>(None)
                } else {
                    let code: MemberPairingCode = api
                        .call(
                            reqwest::Method::POST,
                            &["members", &username, "pairing-code"],
                            None::<&()>,
                            READ_TIMEOUT,
                        )
                        .await?;
                    Ok(Some(code))
                }
            }
            .await;
            link.view.send_modify(|view| match done {
                Ok(code) => {
                    view.members.problem = None;
                    match code {
                        Some(code) => {
                            let display_name = view
                                .members
                                .members
                                .iter()
                                .find(|member| member.username == username)
                                .map_or_else(
                                    || username.clone(),
                                    |member| member.display_name.clone(),
                                );
                            view.invite = Some(MemberInviteView {
                                username: username.clone(),
                                display_name,
                                code: code.code,
                                expires_at_ms: code.expires_at_ms,
                            });
                        }
                        None => view.invite = None,
                    }
                }
                Err(problem) => view.members.problem = Some(problem),
            });
            link.refresh(false);
        });
    }

    pub(super) fn remove(
        self: &Arc<Self>,
        username: String,
        delete_home: bool,
        keep_bot_data: bool,
    ) {
        let link = Arc::clone(self);
        self.spawn(async move {
            let removal = MemberRemoval {
                delete_home,
                keep_bot_data,
            };
            let done = async {
                let api = link.api()?;
                api.call::<serde_json::Value>(
                    reqwest::Method::POST,
                    &["members", &username, "remove"],
                    Some(&removal),
                    REMOVE_TIMEOUT,
                )
                .await
                .map(drop)
            }
            .await;
            link.view.send_modify(|view| match done {
                Ok(()) => {
                    view.members.problem = None;
                    if view
                        .invite
                        .as_ref()
                        .is_some_and(|code| code.username == username)
                    {
                        view.invite = None;
                    }
                }
                Err(problem) => view.members.problem = Some(problem),
            });
            link.refresh(false);
        });
    }
}
