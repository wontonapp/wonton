//! 服务按 `depends_on` 排程，依赖成环要报错。

use super::super::compose::DependCondition;
use super::{PluginPackage, dry_run, langs, message, package, render_err};

#[test]
fn services_start_in_dependency_order_and_cycles_fail() {
    let yaml = package(
        "  app:\n    image: a\n    depends_on: {db: {condition: service_healthy}}\n  \
         db:\n    image: postgres\n    volumes: ['pg:/var/lib/postgresql/data']",
        "  permissions: []",
    );
    let yaml = format!("volumes:\n  pg: {{}}\n{yaml}");
    let plan = dry_run(&PluginPackage::parse(&yaml, &langs()).unwrap(), &langs()).unwrap();
    let names: Vec<&str> = plan.containers.iter().map(|c| c.service.as_str()).collect();
    assert_eq!(names, ["db", "app"]);
    assert_eq!(
        plan.containers[1].depends_on,
        [(
            "wonton-app-test--db".to_owned(),
            DependCondition::ServiceHealthy
        )]
    );
    assert_eq!(plan.volumes, ["wonton-app-test--pg"]);

    let cycle = package(
        "  a:\n    image: a\n    depends_on: [b]\n  b:\n    image: b\n    depends_on: [a]",
        "  permissions: []",
    );
    assert!(render_err(&cycle).contains(&message("plugin-install-render-dependency-cycle", &[])));
}
