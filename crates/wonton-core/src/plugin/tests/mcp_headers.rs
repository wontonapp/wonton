//! `mcp.headers`：引用不存在的密钥、禁止的头名、身份占位符都报错；generate 和 collect 的密钥都能引用。

use super::{PluginPackage, langs, message, package};

#[test]
fn mcp_header_rules_are_enforced() {
    let mcp = |header: &str| {
        package(
            "  mcp:\n    image: nginx",
            &format!(
                "  permissions: []\n  secrets:\n    pat:\n      generate: {{bytes: 32}}\n    \
                 app_token:\n      collect: {{service: mcp, path: /run/token}}\n  mcp:\n    service: mcp\n    \
                 port: 8080\n    transport: streamable-http\n    headers:\n      {header}"
            ),
        )
    };
    let err = |header: &str| {
        PluginPackage::parse(&mcp(header), &langs())
            .unwrap_err()
            .to_string()
    };
    assert!(
        err("Authorization: Bearer {secret:missing}").contains("missing"),
        "{}",
        err("Authorization: Bearer {secret:missing}")
    );
    let forbidden = |name: &str| {
        message(
            "plugin-install-proxy-mcp-prefix",
            &[(
                "error",
                &message(
                    "plugin-install-proxy-mcp-header-forbidden",
                    &[("name", name)],
                ),
            )],
        )
    };
    assert_eq!(err("Host: '{secret:pat}'"), forbidden("Host"));
    assert_eq!(
        err("Mcp-Session-Id: '{secret:pat}'"),
        forbidden("Mcp-Session-Id")
    );
    assert_eq!(
        err("X-Wonton-User: '{user}'"),
        message(
            "plugin-install-proxy-mcp-prefix",
            &[(
                "error",
                &message(
                    "plugin-install-proxy-mcp-identity-placeholder",
                    &[("placeholder", "user"), ("template", "{user}")]
                )
            )]
        )
    );
    assert!(
        PluginPackage::parse(&mcp("Authorization: Bearer {secret:app_token}"), &langs()).is_ok()
    );
    assert!(PluginPackage::parse(&mcp("X-Api-Key: '{secret:pat}'"), &langs()).is_ok());
}
