//! 中继目录和套接字路径：按实例、插件和中继内容区分，长度到上限为止，装之前把目录建好。

use super::super::manager::manager_with_relay_dir;
use super::common::host_webui;
use super::*;

/// 套接字按实例、插件和中继内容区分：几套核心共用一台机器、一个插件有网页和 MCP 都不撞。
#[test]
fn relay_socket_names_differ_per_instance_plugin_and_endpoint() {
    let dir = Path::new(crate::config::DEFAULT_RELAY_DIR);
    let relay = |purpose, service: &str| HostRelay {
        purpose,
        service: service.to_owned(),
        port: 80,
    };
    let web = relay(Purpose::Webui, "web");
    let base = socket_path(dir, &Default::default(), "app-test", &web);
    let instance = Instance::parse(Some("two")).unwrap();
    assert_ne!(base, socket_path(dir, &instance, "app-test", &web));
    assert_ne!(
        base,
        socket_path(dir, &Default::default(), "app-other", &web)
    );
    assert_ne!(
        base,
        socket_path(
            dir,
            &Default::default(),
            "app-test",
            &relay(Purpose::Mcp, "web")
        )
    );
    assert_ne!(
        base,
        socket_path(
            dir,
            &Default::default(),
            "app-test",
            &relay(Purpose::Capability, "web")
        )
    );
    // 文件名定长（`/` + 16 位哈希 + `.sock`）：插件和服务名再长也一样。
    let long = HostRelay::capability("a-very-long-service-name-with-many-dashes", 65535);
    let path = socket_path(dir, &Default::default(), "io.example.the-longest", &long);
    assert_eq!(
        path.as_os_str().len(),
        crate::config::DEFAULT_RELAY_DIR.len() + 22
    );
}

/// 装之前把中继目录连同缺的上级目录建出来（`/run` 下核心自己是建不了的），交给 PUID。
#[tokio::test]
async fn installing_prepares_the_relay_directory() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let relay_dir = dir.path().join("run/nested/relay");
    let m = manager_with_relay_dir(engine, &dir, &relay_dir);
    m.prepare_relay_dir(&super::langs()).unwrap();
    let owner = fs::metadata(&relay_dir).unwrap();
    assert_eq!((owner.uid(), owner.gid()), (m.cfg.puid, m.cfg.pgid));
}

#[test]
fn relay_socket_paths_up_to_the_limit_fit_and_over_it_do_not() {
    use super::super::host_relay::{MAX_SOCKET_PATH, path_too_long};
    let relays = [HostRelay {
        purpose: Purpose::Webui,
        service: "web".to_owned(),
        port: 8123,
    }];
    let instance = Instance::default();
    // 文件名是固定的 16 位哈希加 `.sock`：末段 21 字节，前面补足到目标的字节数。
    let dir_of = |total: usize| {
        let rest = total - "/0000000000000000.sock".len();
        PathBuf::from(format!("/{}", "d".repeat(rest - 1)))
    };
    let fit = dir_of(MAX_SOCKET_PATH);
    assert_eq!(
        socket_path(&fit, &instance, "app-test", &relays[0])
            .as_os_str()
            .len(),
        MAX_SOCKET_PATH
    );
    let langs = Languages::from_header(Some("zh-Hans"));
    assert_eq!(
        path_too_long(&fit, &instance, "app-test", &relays, &langs),
        None
    );
    let over = dir_of(MAX_SOCKET_PATH + 1);
    assert_eq!(
        socket_path(&over, &instance, "app-test", &relays[0])
            .as_os_str()
            .len(),
        MAX_SOCKET_PATH + 1
    );
    let problem = path_too_long(&over, &instance, "app-test", &relays, &langs).unwrap();
    assert!(problem.contains("路径太长"), "{problem}");
    assert!(problem.contains(&over.display().to_string()), "{problem}");
    assert!(problem.contains("107"), "{problem}");
}

#[tokio::test]
async fn an_over_long_socket_path_fails_the_install_before_any_container() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    // 120 字符的一段保证套接字路径超过上限，与临时目录本身的长短无关。
    let relay_dir = dir.path().join("d".repeat(120));
    let m = manager_with_relay_dir(engine, &dir, &relay_dir);
    let error = m
        .install(
            &host_webui(8123),
            &[Permission::NetworkHost],
            super::langs(),
        )
        .await
        .unwrap_err();
    assert_eq!(error.kind(), "unsupported");
    let message = error.to_string();
    // 套接字路径随临时目录变，断言目录拼接前的句子主干和上限字节数。
    let expected = crate::l10n::text(
        &super::langs(),
        "plugin-install-relay-path-too-long",
        &[
            ("path", "".into()),
            ("bytes", "".into()),
            ("max", "107".into()),
        ],
    );
    let stem = expected.split('(').next().unwrap();
    assert!(message.contains(stem), "{message}");
    assert!(message.contains("107"), "{message}");
    assert!(docker.containers().is_empty(), "{:?}", docker.containers());
}
