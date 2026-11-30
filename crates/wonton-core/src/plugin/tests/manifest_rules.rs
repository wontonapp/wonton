//! 清单规则：保留的标签前缀、YAML 合并键和必填字段。

use super::{PluginPackage, dry_run, env_of, langs, package, render_err};

#[test]
fn reserved_labels_and_yaml_merge_keys() {
    let reserved = package(
        "  web:\n    image: nginx\n    labels: {wonton.plugin: other}",
        "  permissions: []",
    );
    assert!(render_err(&reserved).contains("wonton."));
    let merged = format!(
        "x-env: &env {{A: '1'}}\n{}",
        package(
            "  web:\n    image: nginx\n    environment:\n      <<: *env\n      B: '2'",
            "  permissions: []"
        )
    );
    let plan = dry_run(&PluginPackage::parse(&merged, &langs()).unwrap(), &langs()).unwrap();
    assert_eq!(env_of(&plan.containers[0]), ["A=1", "B=2"]);
}

#[test]
fn manifest_rules_are_enforced() {
    let cases = [
        ("  permissions: [root.access]", "权限"),
        (
            "  permissions: []\n  webui: {service: web, port: 80, sso: oidc}",
            "redirect_paths",
        ),
        (
            "  permissions: []\n  webui: {service: nope, port: 80}",
            "nope",
        ),
    ];
    for (manifest, needle) in cases {
        let err = PluginPackage::parse(&package("  web:\n    image: nginx", manifest), &langs())
            .unwrap_err();
        assert!(err.to_string().contains(needle), "{manifest}: {err}");
    }
    let with_title = |title: &str| {
        format!(
            "services:\n  web:\n    image: nginx\nx-wonton:\n  spec: '0.4'\n  id: app.test\n  version: 1.0.0\n  \
             kind: app\n  title: {title}\n  description: {{zh: 测, en: T}}\n  permissions: []"
        )
    };
    assert!(PluginPackage::parse(&with_title("{en: Test}"), &langs()).is_ok());
    assert!(PluginPackage::parse(&with_title("{}"), &langs()).is_err());
}
