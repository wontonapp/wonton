//! 清单取值的检查：插值出错带字段路径、未知 chat_layout、YAML 布尔、depends_on 指向不存在的服务。

use super::super::super::check::Report;
use super::common::*;

/// 插值出错时，检查结果里带字段路径（和安装时报的是同一条错误）。
#[tokio::test]
async fn interpolation_errors_name_the_field() {
    let dir = repo(&compose(
        "  web:\n    image: nginx\n    entrypoint: [sh, -c, \"echo $@\"]",
        "",
    ));
    let report = run(dir.path(), false).await.unwrap();
    assert!(
        report.problems.iter().any(|p| p.contains("entrypoint[2]")),
        "{report:?}"
    );
}

/// 显示方式的取值写错时和安装时报同一条错误。
#[tokio::test]
async fn an_unknown_chat_layout_is_reported() {
    let compose = compose("  bot:\n    image: echo", "  bot: {chat_layout: hologram}")
        .replace("permissions: []", "permissions: [matrix.bot]");
    let dir = repo(&compose);
    let err = run(dir.path(), false).await.unwrap_err();
    assert!(err.contains("bot.chat_layout"), "{err}");
}

#[tokio::test]
async fn environment_values_that_yaml_reads_as_booleans_are_called_out() {
    let bare_warnings = |report: &Report| -> Vec<String> {
        report
            .warnings
            .iter()
            .filter(|w| w.contains("is a bare"))
            .cloned()
            .collect()
    };
    // 映射写法里裸写的 on/off 会被 YAML 1.1 的工具当成布尔；加了引号和 true/false 的不管。
    let mapped = compose(
        "  web:\n    image: nginx:1.27\n    environment:\n      MOTD_ON: on  # 行尾注释\n\
         \x20     QUIET: off\n      LOUD: 'yes'\n      DEBUG: true\n",
        "",
    );
    let report = run(repo(&mapped).path(), false).await.unwrap();
    let called = bare_warnings(&report);
    assert_eq!(called.len(), 2, "{:?}", report.warnings);
    assert!(called[0].contains("environment.MOTD_ON"), "{}", called[0]);
    assert!(called[0].contains("`on`"), "{}", called[0]);
    assert!(called[1].contains("environment.QUIET"), "{}", called[1]);

    // 列表写法整条是字符串，不会被当成布尔，不提醒。
    let list = compose(
        "  web:\n    image: nginx:1.27\n    environment:\n      - SANDBOX=off\n",
        "",
    );
    let report = run(repo(&list).path(), false).await.unwrap();
    assert!(bare_warnings(&report).is_empty(), "{:?}", report.warnings);
}

#[tokio::test]
async fn depends_on_pointing_at_a_missing_service_is_called_out() {
    let services = "  web:\n    image: nginx:1.27\n    depends_on:\n      db:\n        condition: service_healthy\n\
                    \x20     gone: {condition: service_started}\n  db:\n    image: postgres:17\n";
    let report = run(repo(&compose(services, "")).path(), false)
        .await
        .unwrap();
    let called: Vec<&str> = report
        .warnings
        .iter()
        .filter(|w| w.contains("depends_on"))
        .map(String::as_str)
        .collect();
    let [missing] = called[..] else {
        panic!("{:?}", report.warnings)
    };
    assert!(missing.contains("services.web.depends_on"), "{missing}");
    assert!(missing.contains("`gone`"), "{missing}");

    // 短语法里指不存在的服务同样提醒；指到了的不提醒。
    let short = "  web:\n    image: nginx:1.27\n    depends_on: [db, cache]\n  db:\n    image: postgres:17\n";
    let report = run(repo(&compose(short, "")).path(), false).await.unwrap();
    let called: Vec<&str> = report
        .warnings
        .iter()
        .filter(|w| w.contains("depends_on"))
        .map(String::as_str)
        .collect();
    let [missing] = called[..] else {
        panic!("{:?}", report.warnings)
    };
    assert!(missing.contains("`cache`"), "{missing}");

    let ok = "  web:\n    image: nginx:1.27\n    depends_on: [db]\n  db:\n    image: postgres:17\n";
    let report = run(repo(&compose(ok, "")).path(), false).await.unwrap();
    assert!(
        !report.warnings.iter().any(|w| w.contains("depends_on")),
        "{:?}",
        report.warnings
    );
}
