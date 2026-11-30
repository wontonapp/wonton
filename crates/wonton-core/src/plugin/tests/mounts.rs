//! 宿主路径、共享文件夹和绑定挂载：只许落在应用数据与已授权的共享下，不能互相嵌套，属主要跟服务用户一致。

use super::super::hostdir::Owner;
use super::super::manifest::Permission;
use super::super::render::RenderError;
use super::{PluginPackage, dry_run, langs, package, render_err};

#[test]
fn host_paths_are_confined_to_app_data_and_granted_shares() {
    for volume in [
        "/etc:/host-etc",
        "/var/run/docker.sock:/var/run/docker.sock",
        "${WONTON_APP_DATA}/../escape:/x",
        "./data:/data",
        "undeclared:/data",
    ] {
        let yaml = package(
            &format!("  web:\n    image: nginx\n    volumes: ['{volume}']"),
            "  permissions: []",
        );
        assert!(!render_err(&yaml).is_empty(), "{volume} 应被拒绝");
    }
    let share = |volume: &str, access: &str| {
        package(
            &format!("  web:\n    image: nginx\n    volumes: ['{volume}']"),
            &format!("  permissions: ['storage.share.photos:{access}']"),
        )
    };
    let ro = PluginPackage::parse(
        &share("${WONTON_SHARE_PHOTOS}:/photos:ro", "read"),
        &langs(),
    )
    .unwrap();
    assert_eq!(
        ro.manifest.permissions,
        [Permission::StorageShare {
            name: "photos".into(),
            access: super::super::manifest::Access::Read
        }]
    );
    dry_run(&ro, &langs()).unwrap();
    assert!(render_err(&share("${WONTON_SHARE_PHOTOS}:/photos", "read")).contains(":ro"));
    dry_run(
        &PluginPackage::parse(&share("${WONTON_SHARE_PHOTOS}:/photos", "write"), &langs()).unwrap(),
        &langs(),
    )
    .unwrap();
    let undeclared = package(
        "  web:\n    image: nginx\n    volumes: ['${WONTON_SHARE_MUSIC}:/music:ro']",
        "  permissions: []",
    );
    assert!(render_err(&undeclared).contains("WONTON_SHARE_MUSIC"));
}

/// 两个服务，各自挂载给定的卷。
fn two_services(web: &str, worker: &str) -> PluginPackage {
    let yaml = package(
        &format!(
            "  web:\n    image: nginx\n    volumes: [{web}]\n  \
             worker:\n    image: nginx\n    volumes: [{worker}]"
        ),
        "  permissions: []",
    );
    PluginPackage::parse(&yaml, &langs()).unwrap()
}

#[test]
fn bind_mounts_of_one_plugin_must_not_nest() {
    // #20 的复现：能写外层目录的容器把内层的源换成指向 / 的软链接，重启后就挂上了宿主根目录。
    let nested = [
        (
            "'${WONTON_APP_DATA}:/a', '${WONTON_APP_DATA}/x:/x'",
            "",
            "web",
        ),
        (
            "'${WONTON_APP_DATA}/./:/a', '${WONTON_APP_DATA}//x/:/x'",
            "",
            "web",
        ),
        (
            "'${WONTON_APP_DATA}/data:/data'",
            "'${WONTON_APP_DATA}/data/x:/x:ro'",
            "worker",
        ),
    ];
    for (web, worker, inner) in nested {
        let err = dry_run(&two_services(web, worker), &langs()).unwrap_err();
        assert!(
            matches!(&err, RenderError::Service { service, .. } if service == inner),
            "{web} / {worker}: {err}"
        );
    }
    // 同一个目录挂进多个服务、并列的目录（包括名字是前缀的）都可以。
    let shared = two_services(
        "'${WONTON_APP_DATA}/data:/data', '${WONTON_APP_DATA}/data2:/data2'",
        "'${WONTON_APP_DATA}/data/:/data:ro'",
    );
    let plan = dry_run(&shared, &langs()).unwrap();
    let app_data = std::path::Path::new("/wonton-dry-run/apps/app-test");
    let dirs: Vec<_> = plan.dirs.keys().cloned().collect();
    assert_eq!(dirs, [app_data.join("data"), app_data.join("data2")]);
}

#[test]
fn data_dirs_belong_to_the_user_of_the_service_mounting_them() {
    let owner_of = |user: &str| {
        let yaml = package(
            &format!(
                "  web:\n    image: nginx\n{user}    volumes: ['${{WONTON_APP_DATA}}/data:/data']"
            ),
            "  permissions: []",
        );
        let plan = dry_run(&PluginPackage::parse(&yaml, &langs()).unwrap(), &langs())?;
        Ok::<_, RenderError>(plan.dirs.values().copied().collect::<Vec<_>>())
    };
    // 没写或是 root：以 root 启动、再按 PUID/PGID 降权的镜像，交给 PUID:PGID（演练里是 1000:1000）。
    let puid = Owner {
        uid: 1000,
        gid: 1000,
    };
    for user in ["", "    user: root\n", "    user: '0:0'\n"] {
        assert_eq!(owner_of(user).unwrap(), [puid], "{user}");
    }
    let magpie = Owner {
        uid: 65532,
        gid: 65532,
    };
    assert_eq!(owner_of("    user: '65532:65532'\n").unwrap(), [magpie]);
    // 用户名或只有 uid：核心看不出是谁。
    for user in ["    user: nobody\n", "    user: '1000'\n"] {
        let err = owner_of(user).unwrap_err();
        assert!(matches!(err, RenderError::Service { .. }), "{user}: {err}");
    }
    // 同一个目录挂进两个服务，属主必须一样。
    let same = two_services(
        "'${WONTON_APP_DATA}/data:/data'",
        "'${WONTON_APP_DATA}/data:/data:ro'",
    );
    dry_run(&same, &langs()).unwrap();
    let yaml = package(
        "  web:\n    image: nginx\n    volumes: ['${WONTON_APP_DATA}/data:/data']\n  \
         worker:\n    image: nginx\n    user: '65532:65532'\n    volumes: ['${WONTON_APP_DATA}/data:/data']",
        "  permissions: []",
    );
    let err = dry_run(&PluginPackage::parse(&yaml, &langs()).unwrap(), &langs()).unwrap_err();
    assert!(matches!(err, RenderError::Service { .. }), "{err}");
}

#[test]
fn shares_are_mounted_only_at_their_root() {
    // 共享文件夹由多个插件共用，有写权限的插件能把其中的子目录换成软链接。
    let share = |volume: &str| {
        let yaml = package(
            &format!("  web:\n    image: nginx\n    volumes: ['{volume}']"),
            "  permissions: ['storage.share.photos:write']",
        );
        dry_run(&PluginPackage::parse(&yaml, &langs()).unwrap(), &langs())
    };
    for volume in [
        "${WONTON_SHARE_PHOTOS}/2024:/photos",
        "${WONTON_SHARE_PHOTOS}/a/b:/photos:ro",
    ] {
        let err = share(volume).unwrap_err();
        assert!(
            matches!(err, RenderError::Service { .. }),
            "{volume}: {err}"
        );
    }
    let plan = share("${WONTON_SHARE_PHOTOS}/:/photos").unwrap();
    let host = plan.containers[0].body.host_config.as_ref().unwrap();
    let mount = &host.mounts.as_ref().unwrap()[0];
    assert_eq!(
        mount.source.as_deref(),
        Some("/wonton-dry-run/shares/photos")
    );
}
