//! 镜像自带的健康检查：配了代理时改写成不走代理，没配代理时不动。

use super::*;

#[tokio::test]
async fn image_healthchecks_are_rewritten_only_when_a_proxy_is_configured() {
    let compose = package(
        "  web:\n    image: nginx\n  sealed:\n    image: nginx\n    network_mode: none",
        "  permissions: [network.egress]",
    );
    let package = PluginPackage::parse(&compose, &super::langs()).unwrap();
    let (docker, engine) = FakeDocker::start().await;
    docker.set_image_healthcheck(
        "nginx",
        json!({"Test": ["CMD", "wget", "http://127.0.0.1/"], "Interval": 5_000_000_000_i64}),
    );
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);

    let (ctx, mut plan) = with_proxy(&package);
    m.rewrite_image_healthchecks(&ctx, &mut plan).await.unwrap();
    let check = service(&plan, "web").body.healthcheck.clone().unwrap();
    assert_eq!(
        check.test.unwrap(),
        ["CMD", "wget", "-Y", "off", "http://127.0.0.1/"]
    );
    assert_eq!(check.interval, Some(5_000_000_000));
    assert_eq!(service(&plan, "sealed").body.healthcheck, None);

    let ctx = dry_run_context(&package);
    let mut plan = render(&package, &ctx, &super::langs()).unwrap();
    m.rewrite_image_healthchecks(&ctx, &mut plan).await.unwrap();
    assert_eq!(service(&plan, "web").body.healthcheck, None);
}
