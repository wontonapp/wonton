//! 清单写法：能冒充主人的身份头、自己登录的网页、局域网借不到的凭据；客户端地址和密码变量的约束。

use super::*;

#[test]
fn identity_headers_switch_the_whole_service_unless_it_trusts_only_the_core() {
    let more = ", {service: web, port: 139}, {service: smb, port: 445}";
    let wide = parsed(&app(80, IDENTITY, "TRUST: 0.0.0.0/0", more));
    assert_eq!(ports_of(&wide), [80, 139]);
    assert_eq!(open_ports(&wide, false).len(), 1, "别的服务的端口照开");
    assert_eq!(open_ports(&wide, true).len(), 3);

    let unset = parsed(&app(80, IDENTITY, "A: b", ""));
    assert_eq!(ports_of(&unset), [80], "没写信任的代理地址也算");
    let only_core = parsed(&app(80, IDENTITY, "TRUST: '${WONTON_CORE_ADDRESS}/32'", ""));
    assert_eq!(ports_of(&only_core), [0u16; 0]);
    let cidr = parsed(&app(80, IDENTITY, "TRUST: '${WONTON_GATEWAY_CIDR}'", ""));
    assert_eq!(ports_of(&cidr), [0u16; 0]);
    let widened = parsed(&app(
        80,
        IDENTITY,
        "TRUST: '${WONTON_CORE_ADDRESS}/32,::/0'",
        "",
    ));
    assert_eq!(ports_of(&widened), [80], "作者放宽了");
}

#[test]
fn apps_with_their_own_login_switch_only_the_webui_port() {
    let own = parsed(&app(80, OWN_LOGIN, "A: b", ", {service: web, port: 139}"));
    assert_eq!(ports_of(&own), [80]);
    assert_eq!(open_ports(&own, false).len(), 1);
}

#[test]
fn logins_the_lan_cannot_borrow_need_no_switch() {
    let secret = "sso: proxy, proxy: {headers: {X-Key: '{secret:key}'}}";
    let compose = app(80, secret, "A: b", "").replace(
        "  permissions:",
        "  secrets:\n    key: {generate: {bytes: 32}}\n  permissions:",
    );
    assert_eq!(switched(&parsed(&compose)), None);
    assert_eq!(open_ports(&parsed(&compose), false).len(), 1);
}

#[test]
fn the_client_address_needs_a_host_and_its_password_a_generated_secret() {
    assert!(PluginPackage::parse(&with_client(80, CLIENT), &super::langs()).is_ok());
    for bad in [
        "{address: 'http://nas:4533', username: '{user}', password: '{secret:pw}'}",
        "{address: 'http://{host}', username: '{user}', password: '{secret:other}'}",
        "{address: 'http://{host}', username: '{what}', password: '{secret:pw}'}",
    ] {
        assert!(
            PluginPackage::parse(&with_client(80, bad), &super::langs()).is_err(),
            "{bad}"
        );
    }
}
