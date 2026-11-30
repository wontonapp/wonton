//! 权限项和它怎么判：放行、要管理员批、不行。

use serde::{Deserialize, Serialize};

use super::scope::{AdminScope, AppScope};

/// 权限不够时的错误类别（HTTP 403），取代原来的 `owner_only`。响应体是 [`PermissionRequired`]。
pub const PERMISSION_REQUIRED: &str = "permission_required";

/// 一个角色的权限项。新加的项在旧 App 上不显示；旧核心不认识的项被忽略；没写的项按最严的算。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Permissions {
    /// 能打开哪些应用：底栏、插件列表、网页、总线上的工具都按它过滤。
    pub open_apps: AppScope,
    /// 在哪些应用里当管理员，插件看到的 [`super::Capability::PluginAdmin`] 由它来。
    pub plugin_admin: AdminScope,
    /// 装、删、升级应用。
    pub install_apps: Gate,
    /// 接 provider、填 key、设额度。
    pub model_settings: bool,
    /// 升级核心、镜像加速、代理、局域网、第三方入口；建、管共享 Bot。
    pub server_settings: bool,
    /// 发邀请码、批加入请求、移除主人以外的人、吊销他们的设备、批“要管理员批”的卡片和请求。不能分配角色。
    pub manage_members: bool,
    /// 加好友、接受好友请求。
    pub add_friends: Gate,
    /// 把自己能打开的应用临时分享给某个人。
    pub share_apps: bool,
    /// 让 AI 动手到哪一级。
    pub ai: AiLevel,
    /// 能用很高、最高级插件的工具（ADR-0036）。
    pub privileged_tools: bool,
    /// 有私人 Bot 和私人空间。
    pub private_bot: bool,
    /// 共享 Bot 听这个人的。
    pub shared_bots: bool,
    /// 能在群里把自己的 Bot 给别人用（ADR-0083 的房间表）。
    pub lend_own_bot: bool,
}

impl Default for Permissions {
    fn default() -> Self {
        Self::strictest()
    }
}

impl Permissions {
    /// 这一项放不放行。“能打开哪些应用”只看有没有一个应用；“在哪些应用里当管理员”同理。
    pub fn allows(&self, item: PermissionItem) -> bool {
        match item {
            // 主人不在角色里，角色的权限项上永远为假。
            PermissionItem::Owner => false,
            PermissionItem::OpenApps => match &self.open_apps {
                AppScope::All => true,
                AppScope::Selected { plugin_ids } => !plugin_ids.is_empty(),
                AppScope::Other => false,
            },
            PermissionItem::PluginAdmin => match &self.plugin_admin {
                AdminScope::AllOpenable => true,
                AdminScope::Selected { plugin_ids } => !plugin_ids.is_empty(),
                // 一个应用都打不开时不可能是这些应用的管理员。
                AdminScope::NoApps | AdminScope::Other => false,
            },
            PermissionItem::InstallApps => self.install_apps == Gate::Allow,
            PermissionItem::ModelSettings => self.model_settings,
            PermissionItem::ServerSettings => self.server_settings,
            PermissionItem::ManageMembers => self.manage_members,
            PermissionItem::AddFriends => self.add_friends == Gate::Allow,
            PermissionItem::ShareApps => self.share_apps,
            PermissionItem::Ai => self.ai != AiLevel::Other,
            PermissionItem::PrivilegedTools => self.privileged_tools,
            PermissionItem::PrivateBot => self.private_bot,
            PermissionItem::SharedBots => self.shared_bots,
            PermissionItem::LendOwnBot => self.lend_own_bot,
            PermissionItem::Other => false,
        }
    }

    /// 每一项权限和它是放行、要管理员批还是不行，按 [`PermissionItem::ALL`] 的顺序。
    /// 给被别人邀请时看的加入页用：`allowed` 的布尔表达看不出“要管理员批”；被邀请人都不是主人，不列主人这一项。
    pub fn abilities(&self) -> Vec<crate::JoinAbility> {
        PermissionItem::ALL
            .into_iter()
            .filter(|item| *item != PermissionItem::Owner)
            .map(|item| crate::JoinAbility {
                item,
                state: self.ability_state(item),
            })
            .collect()
    }

    /// 一项权限的取值：放行、要管理员批或不行。
    fn ability_state(&self, item: PermissionItem) -> crate::JoinAbilityState {
        use crate::JoinAbilityState::{Allowed, NeedsAdmin, NotAllowed};
        match item {
            PermissionItem::OpenApps => match &self.open_apps {
                AppScope::All => Allowed,
                AppScope::Selected { plugin_ids } if !plugin_ids.is_empty() => Allowed,
                AppScope::Selected { .. } | AppScope::Other => NotAllowed,
            },
            PermissionItem::PluginAdmin => match &self.plugin_admin {
                AdminScope::AllOpenable => Allowed,
                AdminScope::Selected { plugin_ids } if !plugin_ids.is_empty() => Allowed,
                _ => NotAllowed,
            },
            PermissionItem::InstallApps => gate_state(self.install_apps),
            PermissionItem::AddFriends => gate_state(self.add_friends),
            PermissionItem::ModelSettings => allow(self.model_settings),
            PermissionItem::ServerSettings => allow(self.server_settings),
            PermissionItem::ManageMembers => allow(self.manage_members),
            PermissionItem::ShareApps => allow(self.share_apps),
            PermissionItem::PrivilegedTools => allow(self.privileged_tools),
            PermissionItem::PrivateBot => allow(self.private_bot),
            PermissionItem::SharedBots => allow(self.shared_bots),
            PermissionItem::LendOwnBot => allow(self.lend_own_bot),
            PermissionItem::Ai => match self.ai {
                AiLevel::ReadOnly | AiLevel::SelfConfirms => Allowed,
                AiLevel::AdminApprovesDeletes => NeedsAdmin,
                AiLevel::Other => NotAllowed,
            },
            PermissionItem::Owner | PermissionItem::Other => NotAllowed,
        }
    }

    /// 主人的全部权限：主人有角色之外的一切（ADR-0088）。
    pub fn owner() -> Self {
        Self {
            open_apps: AppScope::All,
            plugin_admin: AdminScope::AllOpenable,
            install_apps: Gate::Allow,
            model_settings: true,
            server_settings: true,
            manage_members: true,
            add_friends: Gate::Allow,
            share_apps: true,
            ai: AiLevel::SelfConfirms,
            privileged_tools: true,
            private_bot: true,
            shared_bots: true,
            lend_own_bot: true,
        }
    }

    /// 一项都不给的取值。记录或角色读不到、取值不认识时按它算（ADR-0088“最严的处理”）。
    pub fn strictest() -> Self {
        Self {
            open_apps: AppScope::Selected {
                plugin_ids: Vec::new(),
            },
            plugin_admin: AdminScope::NoApps,
            install_apps: Gate::Deny,
            model_settings: false,
            server_settings: false,
            manage_members: false,
            add_friends: Gate::Deny,
            share_apps: false,
            ai: AiLevel::ReadOnly,
            privileged_tools: false,
            private_bot: false,
            shared_bots: false,
            lend_own_bot: false,
        }
    }
}

fn gate_state(gate: Gate) -> crate::JoinAbilityState {
    use crate::JoinAbilityState::{Allowed, NeedsAdmin, NotAllowed};
    match gate {
        Gate::Allow => Allowed,
        Gate::AskAdmin => NeedsAdmin,
        Gate::Deny | Gate::Other => NotAllowed,
    }
}

fn allow(value: bool) -> crate::JoinAbilityState {
    if value {
        crate::JoinAbilityState::Allowed
    } else {
        crate::JoinAbilityState::NotAllowed
    }
}

/// 能、要管理员批、不能。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum Gate {
    Allow,
    AskAdmin,
    #[default]
    Deny,
    /// 按 [`Self::Deny`] 处理。
    #[serde(other)]
    Other,
}

/// AI 动手的级别，从低到高。按 MCP 的工具注解分：只读的、会改不删的、会删会覆盖的。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum AiLevel {
    /// 只给只读的工具。
    ReadOnly,
    /// 会改的自己确认，会删、会覆盖的要管理员批；都不能放宽。
    AdminApprovesDeletes,
    /// 会改、会删的都自己确认，能放宽（ADR-0024）。
    SelfConfirms,
    /// 按 [`Self::ReadOnly`] 处理。
    #[serde(other)]
    Other,
}

impl AiLevel {
    /// [`super::BOT_AI_LEVEL_ENV`] 里的写法。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnly => "read_only",
            Self::AdminApprovesDeletes => "admin_approves_deletes",
            Self::SelfConfirms => "self_confirms",
            Self::Other => "other",
        }
    }
}

/// [`PERMISSION_REQUIRED`] 的响应体：缺哪一项。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PermissionRequired {
    pub missing: PermissionItem,
}

/// 被挡下时缺的那一项。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum PermissionItem {
    /// 只有主人能做：管角色、分配角色、危险模式。
    Owner,
    OpenApps,
    PluginAdmin,
    InstallApps,
    ModelSettings,
    ServerSettings,
    ManageMembers,
    AddFriends,
    ShareApps,
    Ai,
    PrivilegedTools,
    PrivateBot,
    SharedBots,
    LendOwnBot,
    #[serde(other)]
    Other,
}

impl PermissionItem {
    /// 按 ADR-0088 表格的顺序列出的全部权限项，`Other` 除外。壳按它把能做的事写成一行行说明。
    pub const ALL: [Self; 14] = [
        Self::OpenApps,
        Self::PluginAdmin,
        Self::InstallApps,
        Self::ModelSettings,
        Self::ServerSettings,
        Self::ManageMembers,
        Self::AddFriends,
        Self::ShareApps,
        Self::Ai,
        Self::PrivilegedTools,
        Self::PrivateBot,
        Self::SharedBots,
        Self::LendOwnBot,
        Self::Owner,
    ];
}
