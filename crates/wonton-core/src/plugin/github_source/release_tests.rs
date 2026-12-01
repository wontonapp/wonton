use super::*;

fn tag(name: &str) -> Tag {
    Tag {
        name: name.to_owned(),
        commit: "0".repeat(40),
    }
}

#[test]
fn the_latest_release_is_the_highest_version_without_a_prerelease() {
    let tags = [
        "v1.2.0",
        "v1.10.0",
        "v2.0.0-beta.1",
        "1.11.0",
        "latest",
        "v1.9.9",
    ];
    let found = latest(tags.into_iter().map(tag).collect(), None).unwrap();
    assert_eq!(found.name, "v1.10.0");
    assert!(latest(vec![tag("v1.0.0-rc.1"), tag("nightly")], None).is_none());
}

/// 带子目录时只看 `<子目录最后一段>/v<语义化版本>`（完成标准 4）。
#[test]
fn a_subdirectory_selects_its_own_prefixed_tags() {
    let tags = [
        "v9.0.0",
        "codex/v0.2.0",
        "codex/v0.3.0-beta.1",
        "kimi-code/v1.0.0",
    ]
    .into_iter()
    .map(tag)
    .collect();
    let found = latest(tags, Some("codex")).unwrap();
    assert_eq!(found.name, "codex/v0.2.0");
    assert_eq!(version_of("codex/v0.2.0", Some("codex")), Some("0.2.0"));
    assert_eq!(version_of("v9.0.0", Some("codex")), None);
    assert_eq!(version_of("v9.0.0", None), Some("9.0.0"));
}
