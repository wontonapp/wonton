//! 官方索引（插件规范的“官方索引”）：`index.json` 里每个插件一项，带着插件包每个文件的 sha256 和 compose 原文。
//! 商店列表直接用索引里的 compose，不逐个去取；安装时按 sha256 核对取到的每个文件，所以文件从哪里取都行：
//! 本地的索引目录（`WONTON_STORE_INDEX`，文件按 sha256 放在 `blobs/` 下），或者按提交从 GitHub 取。

mod entry;
mod error;
mod files;
mod filter;
mod parse;
mod types;

pub use error::IndexError;
pub use files::Files;
pub use types::{DocsSpec, FORMAT, Index, IndexEntry, Listed};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::languages::Languages;
    use crate::plugin::package::PluginPackage;

    #[test]
    fn parses_onboarding_catalog() {
        let json = r#"{
            "format": 1,
            "plugins": [],
            "onboarding": {
                "needs": [{
                    "id": "photos",
                    "title": {"zh": "备份照片", "en": "Back up photos"},
                    "plugins": ["app.example.photos"]
                }],
                "prompts": [{"zh": "你能帮我做什么", "en": "What can you help me with"}]
            }
        }"#;

        let index = Index::parse(json.as_bytes(), &Languages::default()).unwrap();
        let onboarding = index.onboarding.unwrap();
        assert_eq!(onboarding.needs[0].plugins, ["app.example.photos"]);
        assert_eq!(index.onboarding_problem, None);
    }

    #[test]
    fn unknown_onboarding_fields_are_ignored() {
        let json = r#"{
            "format": 1,
            "plugins": [],
            "onboarding": {
                "agents": ["com.example.agent"],
                "needs": [{
                    "id": "photos",
                    "title": {"en": "Photos"},
                    "plugins": ["app.example.photos"],
                    "future_need": true
                }],
                "prompts": [{"en": "What can you help me with"}],
                "future_catalog": true
            }
        }"#;

        let index = Index::parse(json.as_bytes(), &Languages::default()).unwrap();
        let onboarding = index.onboarding.unwrap();
        assert_eq!(onboarding.needs[0].id, "photos");
        assert_eq!(index.onboarding_problem, None);
    }

    #[test]
    fn an_unreadable_onboarding_catalog_does_not_reject_the_index() {
        let json = r#"{
            "format": 1,
            "plugins": [],
            "onboarding": {"needs": "not a list"}
        }"#;

        let index = Index::parse(json.as_bytes(), &Languages::default()).unwrap();
        assert_eq!(index.onboarding, None);
        assert!(index.onboarding_problem.is_some());
    }

    #[test]
    fn missing_needs_rejects_only_the_onboarding_catalog() {
        let json = br#"{
            "format": 1,
            "plugins": [],
            "onboarding": {"prompts": []}
        }"#;

        let index = Index::parse(json, &Languages::default()).unwrap();
        assert_eq!(index.onboarding, None);
        assert!(index.onboarding_problem.is_some());
    }

    #[test]
    fn an_index_without_onboarding_has_no_catalog_problem() {
        let index =
            Index::parse(br#"{"format": 1, "plugins": []}"#, &Languages::default()).unwrap();

        assert_eq!(index.onboarding, None);
        assert_eq!(index.onboarding_problem, None);
    }

    fn compose(id: &str) -> String {
        format!(
            "services:\n  web:\n    image: ghcr.io/acme/web:1\n\
             x-wonton:\n  spec: \"0.2\"\n  id: {id}\n  version: 1.0.0\n  kind: app\n  \
             title: {{zh: 你好, en: Hello}}\n  description: {{zh: 打个招呼, en: Say hi}}\n  permissions: []\n"
        )
    }

    fn entry(id: &str, source: &str) -> IndexEntry {
        let package =
            PluginPackage::parse(&compose(id), &Languages::default()).expect("compose 合法");
        IndexEntry::of(&package, source, &"a".repeat(40)).expect("条目合法")
    }

    /// 子目录来源的条目能读懂，且同一仓库的另一个子目录不算重复来源（完成标准 6 的一部分）。
    #[test]
    fn subdirectory_entries_are_understood_and_distinct_per_subdirectory() {
        let index = Index::parse(
            serde_json::to_vec(&serde_json::json!({
                "format": 1,
                "plugins": [
                    entry("app.codex", "github:acme/hello/agents/codex"),
                    entry("app.kimi", "github:acme/hello/apps/kimi"),
                ],
            }))
            .unwrap()
            .as_slice(),
            &Languages::default(),
        )
        .map_err(|e| panic!("{e}"))
        .unwrap();
        assert_eq!(index.plugins.len(), 2);
        assert_eq!(index.plugins[0].subdir.as_deref(), Some("agents/codex"));
        assert_eq!(index.plugins[1].subdir.as_deref(), Some("apps/kimi"));

        // 同一个来源两次才是重复；同一个插件 ID 两次也是重复。
        let duplicate = Index::parse(
            serde_json::to_vec(&serde_json::json!({
                "format": 1,
                "plugins": [
                    entry("app.codex", "github:acme/hello/agents/codex"),
                    entry("app.codex", "github:acme/hello/agents/codex"),
                ],
            }))
            .unwrap()
            .as_slice(),
            &Languages::default(),
        )
        .unwrap();
        assert_eq!(duplicate.plugins.len(), 1);
        assert_eq!(duplicate.skipped.len(), 1);
    }

    /// 读不懂的来源只跳过这一项，别的照常（老核心碰到子目录来源也是这样，完成标准 6 的一部分）。
    #[test]
    fn an_unreadable_source_is_skipped_but_the_rest_survives() {
        let index = Index::parse(
            serde_json::to_vec(&serde_json::json!({
                "format": 1,
                "plugins": [
                    {"source": "github:acme", "version": "1.0.0", "commit": "a".repeat(40), "files": {}, "compose": ""},
                    entry("app.codex", "github:acme/hello/agents/codex"),
                ],
            }))
            .unwrap()
            .as_slice(),
            &Languages::default(),
        )
        .unwrap();
        assert_eq!(index.plugins.len(), 1);
        let [skipped] = &index.skipped[..] else {
            panic!("{index:?}");
        };
        assert_eq!(skipped.source, "github:acme");
    }
}
