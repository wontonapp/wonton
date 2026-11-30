//! `${WONTON_*}` 注入：应用主机名、网关 CIDR，以及只有 SSO 插件才有的 OIDC 变量。

use super::{PluginPackage, dry_run, env_of, langs, package, render_err};

/// 应用按 Host 认请求时要写白名单，compose 插值取不出 `WONTON_APP_URL` 里的主机名。
#[test]
fn the_public_host_is_injected_next_to_the_url() {
    let yaml = package(
        "  web:\n    image: nginx\n    environment:\n      HOSTS: ${WONTON_APP_HOST}",
        "  webui: {service: web, port: 80, sso: none}\n  permissions: []",
    );
    let pkg = PluginPackage::parse(&yaml, &langs()).unwrap();
    let plan = dry_run(&pkg, &langs()).unwrap();
    assert!(
        env_of(&plan.containers[0]).contains(&"HOSTS=app-test.wonton.invalid".to_owned()),
        "{:?}",
        env_of(&plan.containers[0])
    );
}

/// 只收 CIDR 的应用（如 navidrome 的白名单）直接用，不用拼 `${WONTON_CORE_ADDRESS}/32`。
#[test]
fn the_gateway_cidr_is_injected_for_proxy_login() {
    let yaml = package(
        "  web:\n    image: nginx\n    environment:\n      TRUST: '${WONTON_GATEWAY_CIDR}'",
        "  webui: {service: web, port: 80, sso: proxy, proxy: {headers: {Remote-User: '{user}'}}}\n  \
         permissions: []",
    );
    let pkg = PluginPackage::parse(&yaml, &langs()).unwrap();
    let plan = dry_run(&pkg, &langs()).unwrap();
    let expected = format!("TRUST={}/32", super::super::core_address::PLACEHOLDER);
    assert!(env_of(&plan.containers[0]).contains(&expected));
}

#[test]
fn oidc_variables_exist_only_for_sso_plugins() {
    let yaml = package(
        "  web:\n    image: nginx\n    environment:\n      SECRET: ${WONTON_OIDC_CLIENT_SECRET}",
        "  permissions: []\n  webui: {service: web, port: 80}",
    );
    assert!(render_err(&yaml).contains("WONTON_OIDC_CLIENT_SECRET"));
    let no_value = package(
        "  web:\n    image: nginx\n    environment: [HOST_SECRET]",
        "  permissions: []",
    );
    assert!(render_err(&no_value).contains("HOST_SECRET"));
}
