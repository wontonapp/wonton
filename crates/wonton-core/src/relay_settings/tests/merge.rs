//! 三层合并和 `WONTON_RELAYS` 锁定：主人层盖过内置，锁定时不读文件。

use super::*;

#[tokio::test]
async fn builtin_and_owner_layers_merge_and_the_owner_wins() {
    let settings = RelaySettings::open(startup(
        vec![
            relay("https://builtin.example", 0),
            relay("https://both.example", 0),
        ],
        Some("https://both.example;https://mine.example"),
        None,
    ))
    .await
    .unwrap();
    let snapshot = settings.snapshot();
    let urls: Vec<_> = snapshot
        .entries
        .iter()
        .map(|entry| entry.url.as_str())
        .collect();
    // 内置的 both 被主人配置换了档位，mine 是新加的；builtin 留着。
    assert!(urls.contains(&"https://both.example/"));
    assert!(urls.contains(&"https://mine.example/"));
    assert!(urls.contains(&"https://builtin.example/"));
    assert!(snapshot.locked_by_env);
    assert!(
        snapshot
            .entries
            .iter()
            .all(|entry| entry.source == RelaySource::Env || entry.source == RelaySource::Builtin)
    );
}

#[tokio::test]
async fn the_file_is_not_read_when_the_environment_variable_is_set() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("relays.json");
    std::fs::write(
        &path,
        r#"{"relays":[{"url":"https://file.example","tier":0}]}"#,
    )
    .unwrap();
    let settings = RelaySettings::open(startup(
        vec![relay("https://builtin.example", 0)],
        Some("https://env.example"),
        Some(&path),
    ))
    .await
    .unwrap();
    let urls: Vec<_> = settings
        .snapshot()
        .entries
        .into_iter()
        .map(|entry| entry.url)
        .collect();
    assert!(
        urls.contains(&"https://env.example/".to_owned()),
        "{urls:?}"
    );
    assert!(
        !urls.iter().any(|url| url.contains("file.example")),
        "{urls:?}"
    );
}
