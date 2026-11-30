use std::fs;

use wonton_protocol::{AiLevel, AppScope, Gate, Permissions, RoleDraft, RoleTemplate};

use super::templates::seeded;
use super::*;

impl Roles {
    /// 测试用的模板：默认的“朋友”角色开放全部应用，分享和网关用例不被角色范围挡住。
    /// 只有测试用，生产走 `open`/`initial`。
    #[cfg(test)]
    pub(crate) fn initial_for_test() -> Self {
        let roles = Self::initial();
        roles
            .update(
                DEFAULT_INVITE_ROLE,
                &RoleDraft {
                    name: "Friends".into(),
                    permissions: Permissions {
                        open_apps: AppScope::All,
                        ..Permissions::strictest()
                    },
                },
            )
            .expect("内置模板的角色可以改");
        roles
    }
}

fn draft(name: &str) -> RoleDraft {
    RoleDraft {
        name: name.to_owned(),
        permissions: Permissions::strictest(),
    }
}

#[test]
fn a_fresh_store_has_the_four_templates_under_the_least_permissive_default() {
    let dir = tempfile::tempdir().unwrap();
    let roles = Roles::open(dir.path().join("roles.json")).unwrap();
    let all = roles.list();
    let templates: Vec<_> = all.iter().map(|r| r.template).collect();
    assert_eq!(
        templates,
        vec![
            Some(RoleTemplate::Admin),
            Some(RoleTemplate::Family),
            Some(RoleTemplate::Child),
            Some(RoleTemplate::Friend),
        ]
    );
    assert!(all.iter().all(|r| r.name.is_empty()), "模板名由壳本地化");
    assert_eq!(roles.default_invite_role(), DEFAULT_INVITE_ROLE);
    // 模板的取值照 ADR-0088 第 3 节的表。
    assert_eq!(all[0].permissions, Permissions::owner());
    assert_eq!(all[1].permissions.install_apps, Gate::AskAdmin);
    assert_eq!(all[1].permissions.ai, AiLevel::SelfConfirms);
    assert_eq!(all[2].permissions.ai, AiLevel::AdminApprovesDeletes);
    assert_eq!(all[3].permissions.install_apps, Gate::Deny);
}

#[test]
fn created_roles_get_the_smallest_free_id_and_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("roles.json");
    let roles = Roles::open(&path).unwrap();
    let first = roles.create(&draft(" 客人 ")).unwrap();
    let second = roles.create(&draft("邻居")).unwrap();
    assert_eq!((first.id.as_str(), second.id.as_str()), ("role1", "role2"));
    assert_eq!(first.name, "客人", "名字去掉首尾空白");

    let reopened = Roles::open(&path).unwrap();
    assert_eq!(reopened.get("role1").unwrap().name, "客人");
    assert_eq!(reopened.get("role2").unwrap().name, "邻居");
}

#[test]
fn names_must_be_non_empty_unique_and_short() {
    let dir = tempfile::tempdir().unwrap();
    let roles = Roles::open(dir.path().join("roles.json")).unwrap();
    roles.create(&draft("客人")).unwrap();
    assert!(matches!(
        roles.create(&draft("   ")),
        Err(RolesError::Invalid(_))
    ));
    assert!(matches!(
        roles.create(&draft("客人")),
        Err(RolesError::DuplicateName(_))
    ));
    let long = "长".repeat(65);
    assert!(matches!(
        roles.create(&draft(&long)),
        Err(RolesError::Invalid(_))
    ));
    assert_eq!(
        roles.create(&draft(&"长".repeat(64))).unwrap().name.len(),
        64 * 3
    );
}

#[test]
fn the_default_role_and_roles_in_use_cannot_be_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let roles = Roles::open(dir.path().join("roles.json")).unwrap();
    assert!(matches!(
        roles.delete(DEFAULT_INVITE_ROLE, 0),
        Err(RolesError::DefaultRole)
    ));
    let spare = roles.create(&draft("客人")).unwrap();
    assert!(matches!(
        roles.delete(&spare.id, 2),
        Err(RolesError::InUse(_))
    ));
    roles.delete(&spare.id, 0).unwrap();
    assert!(roles.get(&spare.id).is_none());
    assert!(matches!(
        roles.delete("role99", 0),
        Err(RolesError::NotFound(_))
    ));
}

#[test]
fn a_broken_file_stops_startup_and_unknown_values_read_as_the_strictest() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("roles.json");
    fs::write(
        &path,
        "{\"roles\": [], \"default_invite_role\": \"nobody\"}",
    )
    .unwrap();
    assert!(matches!(
        Roles::open(&path),
        Err(RolesError::Corrupt { .. })
    ));

    let mut stored = serde_json::to_value(seeded()).unwrap();
    stored["roles"][1]["permissions"]["install_apps"] = serde_json::json!("ask_parent");
    stored["roles"][1]["permissions"]["watch_tv"] = serde_json::json!(true);
    fs::write(&path, stored.to_string()).unwrap();
    let roles = Roles::open(&path).unwrap();
    assert_eq!(
        roles.get("family").unwrap().permissions.install_apps,
        Gate::Other
    );
    assert_eq!(
        roles.get("family").unwrap().permissions.add_friends,
        Gate::Allow
    );
}

#[test]
fn an_update_keeps_the_id_and_the_template_mark() {
    let dir = tempfile::tempdir().unwrap();
    let roles = Roles::open(dir.path().join("roles.json")).unwrap();
    let record = roles.update("child", &draft("小朋友")).unwrap();
    assert_eq!(record.id, "child");
    assert_eq!(record.template, Some(RoleTemplate::Child));
    assert_eq!(record.permissions.install_apps, Gate::Deny);
    assert_eq!(record.permissions, Permissions::strictest());
    assert!(matches!(
        roles.update("nobody", &draft("X")),
        Err(RolesError::NotFound(_))
    ));
}

#[test]
fn the_default_invite_role_can_be_changed() {
    let dir = tempfile::tempdir().unwrap();
    let roles = Roles::open(dir.path().join("roles.json")).unwrap();
    roles.set_default("child").unwrap();
    assert_eq!(roles.default_invite_role(), "child");
    assert!(matches!(
        roles.set_default("nobody"),
        Err(RolesError::NotFound(_))
    ));
    assert_eq!(roles.delete("friend", 0).map_err(|e| e.to_string()), Ok(()));
}
