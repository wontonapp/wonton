use wonton_protocol::{BotKeeper, Gate, MemberStatus};

use super::super::{Bus, Caller};
use super::Subject;

impl Bus {
    /// 卡片普通收件人的用户名；`None` 是主人。管理员卡片另在 [`Self::audience`] 里冻结完整名单。
    pub(crate) fn recipient(&self, caller: &Caller, subject: Subject) -> Option<String> {
        let BotKeeper::User { username } = &caller.bot.as_ref()?.keeper else {
            return None;
        };
        if username == self.plugins.owner_name() {
            return None;
        }
        match subject {
            Subject::Tool | Subject::ToolDelete => Some(username.clone()),
            Subject::PluginAdmin => self.may_install(username).then(|| username.clone()),
        }
    }

    fn may_install(&self, username: &str) -> bool {
        matches!(self.install_gate_for(username), Gate::Allow)
    }

    fn install_gate_for(&self, username: &str) -> Gate {
        if username == self.plugins.owner_name() {
            return Gate::Allow;
        }
        self.people
            .get()
            .and_then(|people| {
                let member = people.members.get(username)?;
                if member.status != MemberStatus::Joined {
                    return None;
                }
                people
                    .roles
                    .get(&member.role_id)
                    .map(|role| role.permissions.install_apps)
            })
            .unwrap_or(Gate::Deny)
    }

    pub(crate) fn plugin_install_gate(&self, caller: &Caller) -> Gate {
        match caller.bot.as_ref().map(|bot| &bot.keeper) {
            Some(BotKeeper::User { username }) => self.install_gate_for(username),
            None | Some(BotKeeper::Household) => Gate::Allow,
            Some(BotKeeper::Other) => Gate::Deny,
        }
    }

    pub(in crate::mcp) fn require_plugin_install(
        &self,
        caller: &Caller,
    ) -> Result<(), super::super::ToolFailure> {
        match self.plugin_install_gate(caller) {
            Gate::Allow | Gate::AskAdmin => Ok(()),
            Gate::Deny | Gate::Other => Err(super::super::ToolFailure::new(
                "permission_denied",
                "归属人的角色不允许装、卸载或更改应用",
            )),
        }
    }

    pub(crate) fn plugin_admins(&self) -> Vec<String> {
        self.people
            .get()
            .map(|people| {
                people
                    .members
                    .list()
                    .into_iter()
                    .filter(|member| {
                        member.username != self.plugins.owner_name()
                            && member.status == MemberStatus::Joined
                            && people
                                .roles
                                .get(&member.role_id)
                                .is_some_and(|role| role.permissions.manage_members)
                    })
                    .map(|member| member.username)
                    .collect()
            })
            .unwrap_or_default()
    }
}
