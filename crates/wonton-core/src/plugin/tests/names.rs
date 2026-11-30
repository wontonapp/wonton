//! 不同插件的容器名与卷名不能撞。

use super::{PluginPackage, dry_run, langs, package};

pub(super) use super::super::names::container_name;

#[test]
fn container_and_volume_names_differ_across_plugins() {
    // 只用一个 `-` 连接时，app.foo 的 bar-web、bar-data 和 app.foo.bar 的 web、data 重名。
    let plan = |id: &str, service: &str, volume: &str| {
        let services = format!("  {service}:\n    image: nginx\n    volumes: ['{volume}:/data']");
        let yaml = format!(
            "volumes:\n  {volume}: {{}}\n{}",
            package(&services, "  permissions: []")
        )
        .replace("id: app.test", &format!("id: {id}"));
        dry_run(&PluginPackage::parse(&yaml, &langs()).unwrap(), &langs()).unwrap()
    };
    let foo = plan("app.foo", "bar-web", "bar-data");
    let foo_bar = plan("app.foo.bar", "web", "data");
    assert_ne!(foo.containers[0].name, foo_bar.containers[0].name);
    assert_ne!(foo.volumes, foo_bar.volumes);
}
