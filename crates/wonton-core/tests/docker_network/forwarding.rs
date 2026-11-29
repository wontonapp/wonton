//! 核心自身的转发关掉后，仍能经网关优先级 -1 接入插件网络并连到容器。

use super::*;

/// 在容器里跑一条命令，返回退出码。
async fn run_in(container: &str, cmd: &[&str]) -> i64 {
    use bollard::exec::{CreateExecOptions, StartExecResults};
    use futures_util::StreamExt;
    let docker = docker();
    let exec = docker
        .create_exec(
            container,
            CreateExecOptions {
                cmd: Some(cmd.iter().map(|s| (*s).to_owned()).collect()),
                attach_stdout: Some(true),
                attach_stderr: Some(true),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    if let StartExecResults::Attached { mut output, .. } =
        docker.start_exec(&exec.id, None).await.unwrap()
    {
        while output.next().await.is_some() {}
    }
    docker
        .inspect_exec(&exec.id)
        .await
        .unwrap()
        .exit_code
        .unwrap()
}

/// 运行时关闭核心的转发后，核心仍能以网关优先级 -1 接入插件网络并连到容器。
#[tokio::test]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn a_core_with_forwarding_off_still_reaches_plugin_networks() {
    let mut names = test_docker::Names::new();
    let pool = private_pool("forwarding", &mut names).await;
    let engine = Engine::connect()
        .unwrap()
        .with_network_pool(pool, Detector::Here);
    test_docker::ensure_image(&engine, &image()).await;
    let plugin = names.oneshot_network("forward");
    let own = names.oneshot_network("forward-core");
    let core = names.oneshot_container("forward-core");
    let app = names.oneshot_container("forward-app");
    engine
        .create_network(&own, &HashMap::new(), NetworkReach::Egress)
        .await
        .unwrap();
    engine
        .create_network(&plugin, &HashMap::new(), NetworkReach::Egress)
        .await
        .unwrap();
    sleeper(&engine, &app, &plugin).await;
    let body = ContainerCreateBody {
        image: Some(image()),
        cmd: Some(vec!["sleep".to_owned(), "3600".to_owned()]),
        host_config: Some(HostConfig {
            network_mode: Some(own.clone()),
            sysctls: Some(HashMap::from([(
                "net.ipv4.ip_forward".to_owned(),
                "0".to_owned(),
            )])),
            ..Default::default()
        }),
        ..Default::default()
    };
    engine.create_container(&core, body).await.unwrap();
    engine.start_container(&core).await.unwrap();
    let address = engine.core_address(&plugin).await.unwrap();
    engine
        .connect_network_at(
            &plugin,
            &core,
            Endpoint {
                address: Some(address.to_string()),
                aliases: Vec::new(),
                gw_priority: Some(-1),
            },
        )
        .await
        .unwrap();
    let app_ip = engine
        .endpoint_address(&app, &plugin)
        .await
        .unwrap()
        .unwrap();
    let forwarded = run_in(
        &core,
        &["grep", "-q", "^0$", "/proc/sys/net/ipv4/ip_forward"],
    )
    .await;
    let reached = run_in(&core, &["ping", "-c", "1", "-W", "2", &app_ip]).await;
    assert_eq!(forwarded, 0, "核心的 ip_forward 没关");
    assert_eq!(reached, 0, "关了转发后连不到插件网络上的容器");
}
