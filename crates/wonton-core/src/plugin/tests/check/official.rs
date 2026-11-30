//! 官方索引的发布门槛：warning 变不合格、kind system 只收官方索引、写死代理地址。

use super::common::*;

#[tokio::test]
async fn the_official_index_turns_warnings_into_problems_and_wants_store_info() {
    let report = run(repo(&compose(UNPINNED, "")).path(), true)
        .await
        .unwrap();
    for expected in [
        "isn't pinned by digest",
        "has no healthcheck",
        "the official index requires tags",
        "the official index requires license",
        "the official index requires author",
        "the official index requires notices",
    ] {
        assert!(
            report.problems.iter().any(|p| p.contains(expected)),
            "{expected}：{report:?}"
        );
    }
    let pinned = format!(
        "  web:\n    image: nginx:1.27@sha256:{}\n    healthcheck:\n      test: [CMD, nginx, -t]",
        "a".repeat(64)
    );
    let complete = "  tags: {zh: [工具], en: [Tools]}\n  license: MIT\n  author: {name: Example}\n  notices: [NOTICE]";
    let report = run(repo(&compose(&pinned, complete)).path(), true)
        .await
        .unwrap();
    assert!(
        report.problems.is_empty() && report.warnings.is_empty(),
        "{report:?}"
    );
}

#[tokio::test]
async fn kind_system_needs_the_official_flag() {
    let yaml = compose(UNPINNED, "").replace("kind: app", "kind: system");
    let dir = repo(&yaml);
    let member = run(dir.path(), false).await.unwrap();
    assert!(
        member.problems.iter().any(|p| p.contains("kind system")),
        "{member:?}"
    );
    let official = run(dir.path(), true).await.unwrap();
    assert!(
        !official.problems.iter().any(|p| p.contains("kind system")),
        "{official:?}"
    );
}

#[tokio::test]
async fn the_official_index_refuses_hardcoded_proxy_addresses() {
    let services = |environment: &str| {
        format!(
            "  web:\n    image: nginx:1.27@sha256:{}\n    healthcheck:\n      test: [CMD, nginx, -t]\n    \
             environment:\n{environment}",
            "a".repeat(64)
        )
    };
    let complete = "  tags: {zh: [工具], en: [Tools]}\n  license: MIT\n  author: {name: Example}\n  notices: [NOTICE]";
    let hardcoded = services("      http_proxy: http://172.17.0.1:7899");
    let report = run(repo(&compose(&hardcoded, complete)).path(), true)
        .await
        .unwrap();
    assert!(
        report.problems.iter().any(|p| p.contains("http_proxy")),
        "{report:?}"
    );
    // 写成空是这个服务不走代理；引用 WONTON_PROXY_URL 是核心给的地址。两种都收。
    let allowed = services("      HTTP_PROXY: \"\"\n      APP_PROXY: ${WONTON_PROXY_URL}")
        .replace("permissions: []", "");
    let permitted =
        compose(&allowed, complete).replace("permissions: []", "permissions: [network.egress]");
    let report = run(repo(&permitted).path(), true).await.unwrap();
    assert!(report.problems.is_empty(), "{report:?}");
}
