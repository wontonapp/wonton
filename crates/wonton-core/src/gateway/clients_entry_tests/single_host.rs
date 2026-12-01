//! `WONTON_EXTERNAL_URL` 和 `single_host`（ADR-0089 第 5 节、第 8 节 `external_url_contract`）：
//! 三条路看到的 `Host`、`X-Forwarded-*` 相同，换 DNS 服务商不变。

use super::*;

#[tokio::test]
async fn external_url_contract() {
    let home = Home::start().await;
    register(&home);
    let mut seen = Vec::new();
    for provider in ["desec", "cloudflare"] {
        set_provider(&home, provider);
        assert_eq!(
            single_value(&home).await,
            format!("https://{CANONICAL}"),
            "{provider}"
        );
        let hits = three_ways(&home).await;
        assert_eq!(hits.len(), 3);
        for (hit, sent_host) in &hits {
            assert_eq!(hit.value("host"), Some(CANONICAL), "{provider}");
            assert_eq!(hit.value("x-forwarded-proto"), Some("https"), "{provider}");
            assert_eq!(
                hit.value("x-forwarded-host"),
                Some(sent_host.as_str()),
                "{provider}：原来的 Host 要原样留在 X-Forwarded-Host"
            );
        }
        seen.push(
            hits.iter()
                .map(|(hit, _)| {
                    (
                        hit.value("host").map(str::to_owned),
                        hit.value("x-forwarded-proto").map(str::to_owned),
                        hit.value("x-forwarded-host").map(str::to_owned),
                    )
                })
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(seen[0], seen[1], "换 DNS 服务商不改值");
}

#[tokio::test]
async fn host_kept_without_single_host() {
    let home = Home::start().await;
    home.register(ENTRY_APP, "entryapp", true, true);
    let host = home.host("entryapp");
    let reply = home.get(&host, "/", &entry_public()).await;
    assert_eq!(reply.status, StatusCode::OK);
    let hit = home.upstream_hits().remove(0);
    assert_eq!(hit.value("host"), Some(host.as_str()));
    assert_eq!(hit.value("x-forwarded-proto"), Some("https"));
}

#[tokio::test]
async fn canonical_host_uses_the_entry_label_not_the_slug() {
    let home = Home::start().await;
    home.register(SINGLE_APP, "single-2", true, true);
    set_provider(&home, "desec");
    let host = home.host("single-2");
    let reply = home.get(&host, "/", &entry_public()).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    let hit = home.upstream_hits().remove(0);
    assert_eq!(hit.value("host"), Some("single-2.home.example.test"));
    assert_eq!(hit.value("x-forwarded-host"), Some(host.as_str()));
}
