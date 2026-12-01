use super::*;
use crate::plugin::languages::Languages;

#[test]
fn sources_name_a_repo_and_optionally_a_tag_or_commit() {
    let parsed = SourceRef::parse("github:owner/repo.x@v1.2.0", &Languages::default()).unwrap();
    assert_eq!(parsed.repo.to_string(), "owner/repo.x");
    assert_eq!(parsed.wanted, Wanted::Tag("v1.2.0".into()));
    let commit = "a".repeat(40);
    assert_eq!(
        SourceRef::parse(&format!("github:o/r@{commit}"), &Languages::default())
            .unwrap()
            .wanted,
        Wanted::Commit(commit)
    );
    assert_eq!(
        SourceRef::parse("github:o/r", &Languages::default())
            .unwrap()
            .wanted,
        Wanted::Latest
    );
    for bad in [
        "https://github.com/o/r",
        "github:o",
        "github:../r",
        "github:o/r@",
        "github:o/r@../x",
        "github:o/r@a b",
    ] {
        assert!(
            SourceRef::parse(bad, &Languages::default()).is_err(),
            "{bad}"
        );
    }
}

/// 子目录可以有多段，加 tag 或提交号也能读回同样的来源；不合格的子目录按原因拒绝（完成标准 1）。
#[test]
fn a_subdirectory_round_trips_and_bad_ones_say_why() {
    let langs = Languages::default();
    let parsed = SourceRef::parse("github:o/r/agents/kimi-code", &langs).unwrap();
    assert_eq!(parsed.subdir.as_deref(), Some("agents/kimi-code"));
    assert_eq!(parsed.text(), "github:o/r/agents/kimi-code");
    let tagged = SourceRef::parse("github:o/r/agents/kimi-code@kimi-code/v0.1.0", &langs).unwrap();
    assert_eq!(tagged.wanted, Wanted::Tag("kimi-code/v0.1.0".into()));
    assert_eq!(
        tagged.text(),
        "github:o/r/agents/kimi-code@kimi-code/v0.1.0"
    );
    let commit = SourceRef::parse(&format!("github:o/r/sub@{}", "a".repeat(40)), &langs).unwrap();
    assert_eq!(commit.text(), format!("github:o/r/sub@{}", "a".repeat(40)));
    assert_eq!(tagged.tag_prefix(), Some("kimi-code"));
    assert_eq!(parsed.tag_prefix(), Some("kimi-code"));
    for bad in [
        "github:o/r//x",
        "github:o/r/x/",
        "github:o/r//",
        "github:o/r/",
        "github:o/r/./x",
        "github:o/r/x/../y",
        "github:o/r/x/a b",
        "github:o/r/x/y!",
    ] {
        let error = SourceRef::parse(bad, &langs).unwrap_err();
        assert_eq!(error.kind(), "invalid_input", "{bad}");
    }
    let long = "a".repeat(201);
    assert!(SourceRef::parse(&format!("github:o/r/{long}"), &langs).is_err());
    assert!(SourceRef::parse(&format!("github:o/r/{}", "a".repeat(200)), &langs).is_ok());
}

/// 同一仓库最后一段不能重复是规范的事，这里只证明同仓库的两个子目录是两个不同的来源。
#[test]
fn subdirectories_distinguish_sources_of_one_repository() {
    let langs = Languages::default();
    let one = SourceRef::parse("github:o/r/agents/codex", &langs).unwrap();
    let other = SourceRef::parse("github:o/r/apps/codex", &langs).unwrap();
    assert_ne!(one, other);
    assert_eq!(one.text(), "github:o/r/agents/codex");
}
