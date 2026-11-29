//! 传输和改动都留下审计记录。

use super::*;

#[tokio::test]
async fn transfers_and_changes_are_audited() {
    let home = home().await;
    let id = home.f.uploaded("a.txt", b"0123456789");
    home.range(&content(&id), "bytes=2-5", None).await;
    home.call(Method::HEAD, &content(&id)).await;
    let denied = home.f.shared_with_bot("docs/b.txt", "hermes");
    home.get(&content(&denied)).await;
    home.f
        .host
        .rooms
        .lock()
        .unwrap()
        .insert("!room:home".into(), vec!["hermes".into()]);
    home.post(
        &format!("{}/grants", info(&id)),
        &json!({"room": "!room:home"}),
    )
    .await;
    home.post(&format!("{}/send-to-devices", info(&id)), &json!({}))
        .await;
    home.call(Method::DELETE, &info(&id)).await;

    let device = home.device.0.to_string();
    let lines = home.f.audit_lines();
    let brief: Vec<_> = lines
        .iter()
        .map(|line| {
            assert_eq!(line["device"], device.as_str());
            assert!(line["ts"].is_u64());
            (
                line["event"].as_str().unwrap(),
                line["file"].as_str().unwrap().to_owned(),
                line["outcome"].as_str().unwrap(),
            )
        })
        .collect();
    let id = id.to_string();
    assert_eq!(
        brief,
        [
            ("file_download", id.clone(), "ok"),
            ("file_download", denied.to_string(), "not_shared"),
            ("file_grant", id.clone(), "ok"),
            ("file_send_to_devices", id.clone(), "ok"),
            ("file_delete", id.clone(), "ok"),
        ]
    );
    assert_eq!(lines[0]["range"], "2-5");
    assert_eq!(lines[2]["bots"], json!(["hermes"]));
}
