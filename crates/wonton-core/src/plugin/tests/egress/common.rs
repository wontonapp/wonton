//! 各行为子模块共用的夹具：最小插件包、创建网络时的请求、本机 HTTP 服务、带代理的渲染。

use super::*;

pub(super) fn app(permissions: &str) -> String {
    package(
        "  web:\n    image: nginx",
        &format!("  permissions: [{permissions}]"),
    )
}

pub(super) const ISOLATED: &str = "isolated";

/// 创建插件网络时的请求里：（内部网络，IPv4/IPv6 的网关模式）。
pub(super) fn created(docker: &FakeDocker) -> (bool, Value, Value) {
    let body = docker.network("wonton-app-test").expect("插件网络已创建");
    let options = &body["Options"];
    (
        body["Internal"] == true,
        options["com.docker.network.bridge.gateway_mode_ipv4"].clone(),
        options["com.docker.network.bridge.gateway_mode_ipv6"].clone(),
    )
}

/// 在本机起一个 HTTP 服务，返回地址。
pub(in crate::plugin::tests) async fn serve(app: Router) -> std::net::SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr
}

pub(super) fn with_proxy(package: &PluginPackage) -> (InstallContext, Deployment) {
    let mut ctx = dry_run_context(package);
    ctx.egress = Some(EgressVars { host_proxy: None });
    let plan = render(package, &ctx, &super::langs()).unwrap();
    (ctx, plan)
}

pub(super) fn service<'a>(
    plan: &'a Deployment,
    name: &str,
) -> &'a super::super::super::render::ContainerPlan {
    plan.containers.iter().find(|c| c.service == name).unwrap()
}

pub(super) fn package_with_env_ref() -> String {
    package(
        "  web:\n    image: nginx\n    environment:\n      TRUSTED: ${WONTON_CORE_ADDRESS}",
        "  permissions: []",
    )
}
