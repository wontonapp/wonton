//! 渲染时挡掉重叠的 home 挂载，多 Bot 不串身份和 home。

use super::*;

#[test]
fn home_mounts_reject_overlapping_targets_and_unknown_keepers() {
    let text = compose("echo").replace("${WONTON_BOT_DATA}:/data", "${WONTON_BOT_DATA}:/wonton");
    let package = PluginPackage::parse(&text, &super::langs()).unwrap();
    assert!(render(&package, &dry_run_context(&package), &super::langs()).is_err());
    let package = PluginPackage::parse(&compose("echo"), &super::langs()).unwrap();
    let mut ctx = dry_run_context(&package);
    ctx.homes.clear();
    assert!(render(&package, &ctx, &super::langs()).is_err());
}

#[test]
fn rendering_multiple_bots_never_reuses_the_first_bots_identity_or_home() {
    let package = PluginPackage::parse(&compose("echo"), &super::langs()).unwrap();
    let mut ctx = dry_run_context(&package);
    let mut alice = ctx.bots["default"].clone();
    alice.matrix.as_mut().unwrap().user_id = "@alice-bot:test".into();
    ctx.bots.insert("alice".into(), alice);
    ctx.homes.insert(
        "alice".into(),
        super::super::super::private_homes::HomeMount {
            path: "/wonton-dry-run/core/home/alice".into(),
            read_only: true,
        },
    );
    let plan = render(&package, &ctx, &super::langs()).unwrap();
    for bot in ["default", "alice"] {
        let container = plan
            .containers
            .iter()
            .find(|container| container.bot.as_deref() == Some(bot))
            .unwrap();
        let mounts = container
            .body
            .host_config
            .as_ref()
            .unwrap()
            .mounts
            .as_ref()
            .unwrap();
        let home = mounts
            .iter()
            .find(|mount| mount.target.as_deref() == Some("/wonton/home"))
            .unwrap();
        assert_eq!(home.source.as_deref(), ctx.homes[bot].path.to_str());
        assert_eq!(home.read_only, Some(ctx.homes[bot].read_only));
        let data = mounts
            .iter()
            .find(|mount| mount.target.as_deref() == Some("/data"))
            .unwrap();
        assert_eq!(
            data.source.as_deref(),
            ctx.app_data.join("bots").join(bot).to_str()
        );
        assert!(container.body.env.as_ref().unwrap().contains(&format!(
            "USER={}",
            ctx.bots[bot].matrix.as_ref().unwrap().user_id
        )));
    }
}
