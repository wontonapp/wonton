//! webui 的健康检查：0.15 的 spec 门槛、显式 health、AI 等级变量的 spec 下限。

use super::common::*;

#[tokio::test]
async fn webui_without_healthcheck_requires_0_15_and_only_exempts_the_web_service() {
    let pinned = format!("  web:\n    image: nginx:1.27@sha256:{}", "a".repeat(64));
    let complete = "  tags: {zh: [工具], en: [Tools]}\n  license: MIT\n  author: {name: Example}\n  notices: [NOTICE]";
    let webui = "  webui: {service: web, port: 8080, path: /ui}";
    let yaml = compose(&pinned, &format!("{webui}\n{complete}"));
    for (spec, problems) in [("0.14", 1), ("0.15", 0)] {
        let source = yaml.replace("spec: '0.5'", &format!("spec: '{spec}'"));
        let report = run(repo(&source).path(), true).await.unwrap();
        assert_eq!(report.problems.len(), problems, "{report:?}");
        assert!(report.warnings.is_empty(), "{report:?}");
    }
    let sidecar = format!(
        "{pinned}\n  sidecar:\n    image: nginx:1.27@sha256:{}",
        "b".repeat(64)
    );
    let yaml =
        compose(&sidecar, &format!("{webui}\n{complete}")).replace("spec: '0.5'", "spec: '0.15'");
    for official in [false, true] {
        let report = run(repo(&yaml).path(), official).await.unwrap();
        assert_eq!(report.problems.len(), usize::from(official), "{report:?}");
        assert_eq!(report.warnings.len(), usize::from(!official), "{report:?}");
    }
}

#[tokio::test]
async fn explicit_webui_health_still_passes_under_spec_0_13() {
    let pinned = format!("  web:\n    image: nginx:1.27@sha256:{}", "a".repeat(64));
    let extra = "  webui: {service: web, port: 8080, health: /health}\n  tags: {zh: [工具], en: [Tools]}\n  license: MIT\n  author: {name: Example}\n  notices: [NOTICE]";
    let yaml = compose(&pinned, extra).replace("spec: '0.5'", "spec: '0.13'");
    let report = run(repo(&yaml).path(), true).await.unwrap();
    assert!(report.problems.is_empty(), "{report:?}");
    assert!(report.warnings.is_empty(), "{report:?}");
}

// `WONTON_BOT_AI_LEVEL` 是 0.15 才注入的变量：`spec` 写低时 `plugin check` 在发布前就报要升 spec，
// 不要等装到旧核心上才在插值时报“变量没有注入”。
#[tokio::test]
async fn check_names_the_spec_floor_for_the_bot_ai_level_variable() {
    let services = format!(
        "  web:\n    image: nginx:1.27@sha256:{}\n    environment:\n      LEVEL: ${{WONTON_BOT_AI_LEVEL}}",
        "a".repeat(64)
    );
    let report = run(repo(&compose(&services, "")).path(), false)
        .await
        .unwrap();
    assert!(
        report.problems.iter().any(|problem| {
            problem.contains("references WONTON_BOT_AI_LEVEL") && problem.contains("spec \"0.15\"")
        }),
        "{report:?}"
    );
}
