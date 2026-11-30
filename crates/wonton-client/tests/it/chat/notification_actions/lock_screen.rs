//! 锁屏隐私按通知类别开关。

use super::*;

/// 锁屏隐私按类别（ADR-0101 §5）：关掉的类别在通知上标记隐藏，别的类别照旧；默认显示内容。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn the_lock_screen_switch_hides_only_the_category_it_is_set_for() {
    let dir = tempfile::tempdir().unwrap();
    let phone = Phone::open(dir.path());
    let home = Home::start(&[phone.device_id()]).await;
    home.fail_login_tokens(usize::MAX);
    phone.connect(&home);
    wait_connected(&phone).await;

    let expires = now_ms() + 600_000;
    home.set_confirmations(
        vec![json!({
            "id": "install",
            "state": {"type": "pending"},
            "title": "Hermes 想安装 Grafana",
            "lines": [],
            "choices": [{"answer": "approve", "label": "安装"}],
            "expires_at_ms": expires,
        })],
        vec![],
    );
    let payload = json!({
        "server": home.server_id(),
        "confirmation": {"id": "install", "title": "Hermes 想安装 Grafana", "expires_at_ms": expires},
    })
    .to_string()
    .into_bytes();
    let shown = phone
        .resolve_push(payload.clone())
        .await
        .unwrap()
        .expect("在等回答的卡片要通知");
    assert!(!shown.lock_screen_private, "默认显示内容");

    phone
        .dispatch(Action::Settings {
            action: wonton_protocol::SettingsAction::SetLockScreenContent {
                category: wonton_client::NotificationCategory::Confirmation,
                hidden: true,
            },
        })
        .unwrap();
    let hidden = phone
        .resolve_push(payload.clone())
        .await
        .unwrap()
        .expect("在等回答的卡片要通知");
    assert!(hidden.lock_screen_private);
    // 设置页按类别显示这个开关，别的一类不动。
    let subscription = phone.subscribe_settings();
    let categories = tokio::time::timeout(WAIT, async {
        loop {
            let view = subscription.next().await.unwrap();
            let Some(SettingsEntry::Notifications { categories, .. }) = view
                .sections
                .iter()
                .flat_map(|section| section.entries.iter())
                .find(|entry| matches!(entry, SettingsEntry::Notifications { .. }))
            else {
                continue;
            };
            if categories
                .iter()
                .any(|category| category.lock_screen_private)
            {
                return categories.clone();
            }
        }
    })
    .await
    .expect("设置页跟着开关变");
    let private = |category| {
        categories
            .iter()
            .find(|row| row.category == category)
            .expect("每一类都有一行")
            .lock_screen_private
    };
    assert!(private(wonton_client::NotificationCategory::Confirmation));
    assert!(!private(wonton_client::NotificationCategory::Message));

    // 关回去，通知照旧显示内容。
    phone
        .dispatch(Action::Settings {
            action: wonton_protocol::SettingsAction::SetLockScreenContent {
                category: wonton_client::NotificationCategory::Confirmation,
                hidden: false,
            },
        })
        .unwrap();
    let shown = phone
        .resolve_push(payload.clone())
        .await
        .unwrap()
        .expect("在等回答的卡片要通知");
    assert!(!shown.lock_screen_private);
}
