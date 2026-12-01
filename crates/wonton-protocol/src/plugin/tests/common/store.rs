use super::*;

pub(crate) fn store() -> StoreListing {
    let item = StoreItem {
        source: "github:example/wonton-immich".into(),
        id: "app.immich.photos".into(),
        title: "相册".into(),
        subtitle: None,
        summary: "照片备份、人脸与语义搜索".into(),
        installable: true,
        install_gate: crate::Gate::Allow,
        icon: Some(icon("ab")),
        tags: vec!["immich".into(), "照片".into()],
        kind: PluginKind::App,
        version: "2.1.0".into(),
        trust: PluginTrust::Official,
        provider: Some("github.com/example/wonton-immich".into()),
        via_index: None,
        author: Some(PluginAuthor {
            name: "Example".into(),
            url: Some("https://example.com".into()),
        }),
        license: Some("AGPL-3.0-only".into()),
        license_url: None,
        stars: None,
        installed_version: Some("2.0.0".into()),
        security_tier: Some(SecurityTier::Standard),
        high_permissions: false,
        blocked: None,
    };
    StoreListing {
        official: StoreSection {
            plugins: vec![item.clone()],
            fetched_at_ms: Some(1_793_000_000_000),
            problem: None,
            unreadable: Vec::new(),
        },
        added: vec![AddedSource {
            address: "https://example.com/index.json".into(),
            kind: SourceKind::Index,
            provider: "example.com".into(),
            name: Some("Example 的插件".into()),
            section: StoreSection {
                plugins: vec![StoreItem {
                    source: "index+https://example.com/index.json#app.immich.photos".into(),
                    trust: PluginTrust::Community,
                    via_index: Some("example.com".into()),
                    ..item.clone()
                }],
                fetched_at_ms: Some(1_793_000_000_000),
                problem: None,
                unreadable: Vec::new(),
            },
        }],
        community: StoreSection {
            plugins: vec![StoreItem {
                source: "github:someone/wonton-samba".into(),
                trust: PluginTrust::Community,
                stars: Some(42),
                security_tier: Some(SecurityTier::Highest),
                high_permissions: true,
                blocked: Some("宿主是 arm64，这个插件只支持 amd64".into()),
                ..item
            }],
            fetched_at_ms: None,
            problem: Some(StoreProblem {
                reason: StoreFailure::Unreachable,
                details: "连不上 GitHub".into(),
            }),
            unreadable: vec![StoreUnreadable {
                source: "github:acme/old".into(),
                reason: "unknown field `category`".into(),
            }],
        },
    }
}
