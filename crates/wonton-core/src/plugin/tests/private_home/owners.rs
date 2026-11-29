//! 主人和家人的 home 挂载互相隔离，读写随角色，清单只读权限兜底。

use super::*;

#[tokio::test]
async fn owners_have_isolated_mounts_and_role_downgrades_rebuild_only_changed_bots() {
    let bed = Bed::start().await;
    let alice = bed
        .manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    bed.manager
        .ensure_member_bot(&id(), "bob", "bob")
        .await
        .unwrap();
    for (bot, owner) in [("default", "owner"), ("alice", "alice"), ("bob", "bob")] {
        assert_eq!(
            mount(&bed.docker, bot)["Source"],
            bed.dir
                .path()
                .join("core/home")
                .join(owner)
                .display()
                .to_string()
        );
        assert_eq!(mount(&bed.docker, bot)["ReadOnly"], false);
    }
    let shared = bed
        .docker
        .created(&super::super::super::names::container_name(
            "app-test", "web",
        ))
        .unwrap();
    assert!(
        !shared["HostConfig"]["Mounts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|mount| mount["Target"] == "/wonton/home")
    );
    let original = bed
        .manager
        .store
        .bots()
        .entry(&id(), "alice")
        .unwrap()
        .unwrap();
    let count = bed.docker.creations(&container("alice"));
    bed.manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    bed.manager.sync_member_bot_home(&alice).await.unwrap();
    assert_eq!(bed.docker.creations(&container("alice")), count);
    assert_eq!(
        bed.manager
            .store
            .bots()
            .entry(&id(), "alice")
            .unwrap()
            .unwrap(),
        original
    );
    let role = bed.roles.get("family").unwrap();
    let mut permissions = role.permissions;
    permissions.ai = AiLevel::ReadOnly;
    bed.roles
        .update(
            "family",
            &RoleDraft {
                name: "Family".into(),
                permissions: permissions.clone(),
            },
        )
        .unwrap();
    bed.manager.sync_member_bot_home(&alice).await.unwrap();
    assert_eq!(mount(&bed.docker, "alice")["ReadOnly"], true);
    assert_eq!(bed.docker.creations(&container("alice")), count + 1);
    assert_eq!(bed.docker.creations(&container("bob")), 1);
    permissions.private_bot = false;
    bed.roles
        .update(
            "family",
            &RoleDraft {
                name: "Family".into(),
                permissions,
            },
        )
        .unwrap();
    assert!(bed.manager.sync_member_bot_home(&alice).await.is_err());
    assert!(!bed.docker.containers().contains(&container("alice")));
}

#[tokio::test]
async fn unknown_ai_is_read_only_and_roles_can_be_replaced_after_gateway_construction() {
    let bed = Bed::start().await;
    let replacement = Arc::new(Roles::initial());
    let mut permissions = replacement.get("family").unwrap().permissions;
    permissions.ai = AiLevel::Other;
    replacement
        .update(
            "family",
            &RoleDraft {
                name: "Family".into(),
                permissions,
            },
        )
        .unwrap();
    bed.manager.attach_person_roles(replacement);
    bed.manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    assert_eq!(mount(&bed.docker, "alice")["ReadOnly"], true);
}

#[test]
fn manifest_read_permission_forces_read_only_even_for_the_owner() {
    let text = compose("echo").replace("storage.home:write", "storage.home:read");
    let package = PluginPackage::parse(&text, &super::langs()).unwrap();
    let plan = render(&package, &dry_run_context(&package), &super::langs()).unwrap();
    let bot = plan
        .containers
        .iter()
        .find(|container| container.bot.is_some())
        .unwrap();
    let mounts = bot
        .body
        .host_config
        .as_ref()
        .unwrap()
        .mounts
        .as_ref()
        .unwrap();
    assert_eq!(
        mounts
            .iter()
            .find(|mount| mount.target.as_deref() == Some("/wonton/home"))
            .unwrap()
            .read_only,
        Some(true)
    );
}
