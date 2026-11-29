//! 存表：写文件、回读、校验，没有文件时只留在内存。

use super::*;

#[tokio::test]
async fn saving_writes_the_file_and_a_second_open_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("relays.json");
    let settings = RelaySettings::open(startup(
        vec![relay("https://builtin.example", 0)],
        None,
        Some(&path),
    ))
    .await
    .unwrap();
    let update = RelaySettingsUpdate {
        n0: false,
        entries: vec![RelaySettingUpdate {
            url: "https://mine.example".into(),
            token: Some(SecretString::new("secret")),
            quic_port: Some(7843),
            tier: 0,
        }],
    };
    settings.save(update).await.unwrap();
    assert!(!settings.snapshot().n0);
    let reopened = RelaySettings::open(startup(
        vec![relay("https://builtin.example", 0)],
        None,
        Some(&path),
    ))
    .await
    .unwrap();
    let snapshot = reopened.snapshot();
    assert!(!snapshot.n0);
    let entry = snapshot
        .entries
        .iter()
        .find(|entry| entry.url == "https://mine.example/")
        .expect("保存的项读回来了");
    assert_eq!(entry.quic_port, Some(7843));
    assert_eq!(entry.token.as_ref().unwrap().expose(), "secret");
    assert_eq!(entry.source, RelaySource::Settings);
}

#[tokio::test]
async fn an_invalid_file_names_the_path_and_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("relays.json");
    std::fs::write(&path, r#"{"relays":[{"url":"http://a.example"}]}"#).unwrap();
    let error = RelaySettings::open(startup(vec![], None, Some(&path)))
        .await
        .unwrap_err();
    let text = error.to_string();
    assert!(text.contains("relays.json"), "{text}");
    assert!(text.contains("https"), "{text}");
}

#[tokio::test]
async fn saving_while_locked_by_the_environment_is_refused() {
    let settings = RelaySettings::open(startup(vec![], Some("https://env.example"), None))
        .await
        .unwrap();
    let error = settings
        .save(RelaySettingsUpdate {
            n0: true,
            entries: Vec::new(),
        })
        .await
        .unwrap_err();
    assert!(matches!(error, SaveError::Locked), "{error:?}");
}

#[tokio::test]
async fn the_same_url_twice_in_one_save_is_refused() {
    let settings = RelaySettings::open(startup(vec![], None, None))
        .await
        .unwrap();
    let entry = || RelaySettingUpdate {
        url: "https://a.example".into(),
        token: None,
        quic_port: None,
        tier: 0,
    };
    let error = settings
        .save(RelaySettingsUpdate {
            n0: true,
            entries: vec![entry(), entry()],
        })
        .await
        .unwrap_err();
    assert!(matches!(error, SaveError::Invalid(_)), "{error:?}");
}

#[tokio::test]
async fn saving_without_a_file_keeps_the_table_in_memory() {
    let settings = RelaySettings::open(startup(vec![], None, None))
        .await
        .unwrap();
    let snapshot = settings
        .save(RelaySettingsUpdate {
            n0: true,
            entries: vec![],
        })
        .await
        .unwrap();
    // 内置 n0 在最后一档兜底；表不是空的。
    eprintln!(
        "{:?}",
        snapshot
            .entries
            .iter()
            .map(|e| (&e.url, e.source))
            .collect::<Vec<_>>()
    );
    assert!(!snapshot.entries.is_empty());
    assert!(
        snapshot
            .entries
            .iter()
            .any(|entry| entry.source == RelaySource::Builtin)
    );
}

#[tokio::test]
async fn a_removed_builtin_url_stays_removed_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("relays.json");
    let builtin = vec![
        relay("https://builtin.example", 0),
        relay("https://keep.example", 0),
    ];
    let settings = RelaySettings::open(startup(builtin.clone(), None, Some(&path)))
        .await
        .unwrap();
    settings
        .save(RelaySettingsUpdate {
            n0: true,
            entries: vec![],
        })
        .await
        .unwrap();
    let snapshot = RelaySettings::open(startup(builtin, None, Some(&path)))
        .await
        .unwrap()
        .snapshot();
    let urls: Vec<_> = snapshot
        .entries
        .iter()
        .map(|entry| entry.url.as_str())
        .collect();
    assert!(!urls.contains(&"https://builtin.example/"), "{urls:?}");
}
