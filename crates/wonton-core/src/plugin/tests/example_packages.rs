//! `plugins/examples` 下的示例包：要能通过校验，注入的变量和命令拆分符合预期。

use bollard::models::{MountType, RestartPolicyNameEnum};

use super::super::hostdir::Owner;
use super::super::manifest::Sso;
use super::{PluginPackage, dry_run, env_of, example, langs};

#[test]
fn grafana_example_injects_oidc_and_app_url() {
    let pkg = example("grafana");
    let webui = pkg.manifest.webui.as_ref().unwrap();
    assert_eq!(pkg.manifest.id.as_str(), "app.grafana");
    assert_eq!(webui.sso, Sso::Oidc);
    let plan = dry_run(&pkg, &langs()).unwrap();
    assert_eq!(plan.network, "wonton-app-grafana");
    let grafana = &plan.containers[0];
    assert_eq!(grafana.name, "wonton-app-grafana--grafana");
    let env = env_of(grafana);
    for expected in [
        "GF_SERVER_ROOT_URL=http://app-grafana.wonton.invalid/",
        "GF_AUTH_GENERIC_OAUTH_CLIENT_ID=app.grafana",
        "GF_AUTH_GENERIC_OAUTH_CLIENT_SECRET=dry-run",
        "GF_AUTH_GENERIC_OAUTH_TOKEN_URL=http://auth.wonton.invalid/token",
    ] {
        assert!(
            env.contains(&expected.to_owned()),
            "缺少 {expected}：{env:?}"
        );
    }
    assert_eq!(grafana.body.user.as_deref(), Some("1000:1000"));
    let host = grafana.body.host_config.as_ref().unwrap();
    let mount = &host.mounts.as_ref().unwrap()[0];
    assert_eq!(mount.typ, Some(MountType::BIND));
    assert_eq!(
        mount.source.as_deref(),
        Some("/wonton-dry-run/apps/app-grafana/data")
    );
    assert_eq!(
        host.restart_policy.as_ref().unwrap().name,
        Some(RestartPolicyNameEnum::UNLESS_STOPPED)
    );
    assert!(host.port_bindings.is_none(), "插件不得向宿主暴露端口");
    // 应用数据目录要预先创建，交给 Grafana 运行的 ${PUID}:${PGID}。
    let data = std::path::Path::new("/wonton-dry-run/apps/app-grafana/data");
    assert_eq!(
        plan.dirs.get(data),
        Some(&Owner {
            uid: 1000,
            gid: 1000
        })
    );
}

#[test]
fn full_example_is_a_valid_plugin() {
    // 示例引用了包里的图标和设置表单。
    let files = ["icon.png", "settings.schema.json"].map(|f| (f.to_owned(), Vec::new()));
    let pkg = PluginPackage::with_files(include_str!("examples/full.yaml"), files.into(), &langs())
        .unwrap();
    assert_eq!(pkg.manifest.id.as_str(), "app.immich.photos");
    dry_run(&pkg, &langs()).unwrap();
}
#[test]
fn whoami_example_splits_command_like_compose() {
    let pkg = example("whoami");
    let plan = dry_run(&pkg, &langs()).unwrap();
    let cmd = plan.containers[0].body.cmd.clone().unwrap();
    assert_eq!(cmd, ["--port", "8000", "--name", "app.whoami"]);
    let networks = plan.containers[0].body.networking_config.clone().unwrap();
    let endpoint = &networks.endpoints_config.unwrap()["wonton-app-whoami"];
    assert_eq!(
        endpoint.aliases.as_deref(),
        Some(&["web", "web.app-whoami.wonton.internal"].map(String::from)[..])
    );
}
