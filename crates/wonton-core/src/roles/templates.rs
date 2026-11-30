//! 四个模板的初始值（ADR-0088 第 3 节）。

use wonton_protocol::{AiLevel, AppScope, Gate, Permissions, RoleTemplate};

use super::store::Stored;
use super::{DEFAULT_INVITE_ROLE, RoleRecord};

impl RoleRecord {
    fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = id.into();
        self
    }
}

/// 四个模板的初始值（ADR-0088 第 3 节）。模板名留空：壳按模板本地化，主人改过名才存名字。
fn templates() -> Vec<RoleRecord> {
    let selected = || AppScope::Selected {
        plugin_ids: Vec::new(),
    };
    let base = |open_apps: AppScope, template: RoleTemplate| RoleRecord {
        id: String::new(),
        name: String::new(),
        template: Some(template),
        permissions: Permissions {
            open_apps,
            ..Permissions::strictest()
        },
    };
    let admin = RoleRecord {
        permissions: Permissions::owner(),
        ..base(AppScope::All, RoleTemplate::Admin)
    };
    let family = RoleRecord {
        permissions: Permissions {
            install_apps: Gate::AskAdmin,
            add_friends: Gate::Allow,
            ai: AiLevel::SelfConfirms,
            private_bot: true,
            shared_bots: true,
            lend_own_bot: true,
            ..base(selected(), RoleTemplate::Family).permissions
        },
        ..base(selected(), RoleTemplate::Family)
    };
    let child = RoleRecord {
        permissions: Permissions {
            install_apps: Gate::AskAdmin,
            add_friends: Gate::AskAdmin,
            ai: AiLevel::AdminApprovesDeletes,
            private_bot: true,
            shared_bots: true,
            ..base(selected(), RoleTemplate::Child).permissions
        },
        ..base(selected(), RoleTemplate::Child)
    };
    vec![
        admin.with_id("admin"),
        family.with_id("family"),
        child.with_id("child"),
        base(selected(), RoleTemplate::Friend).with_id(DEFAULT_INVITE_ROLE),
    ]
}

pub(super) fn seeded() -> Stored {
    Stored {
        roles: templates(),
        default_invite_role: DEFAULT_INVITE_ROLE.to_owned(),
    }
}
