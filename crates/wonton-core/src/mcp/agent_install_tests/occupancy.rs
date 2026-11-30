//! 官方装的、别的 Bot 写的 id，别的 Bot 来都算占用，报 invalid_input 且零卡片。

use super::*;

/// 占用：官方装的、别的 Bot 写的，别的 Bot 来更新都报 invalid_input 且零卡片。
#[tokio::test]
async fn occupied_ids_are_refused_without_a_card() {
    let b = bench().await;
    // 官方索引装的：Agent 写一个同 id 的包，是占用，不是更新。
    let call = b.s.spawn(INSTALL, json!({"id": "app.example.journal"}));
    let card = b.s.cards.wait_for(1).await;
    b.s.answer(&card.id, Answer::Approve).unwrap();
    call.await.unwrap();

    let (services, x_wonton) = plain("app.example.journal", "9.9.9", "");
    b.write_package("occupied", services, &x_wonton);
    let before = b.s.cards.posted.lock().unwrap().len();
    let result = b.s.call(INSTALL, json!({"dir": "occupied"})).await;
    assert!(
        failed(&result) && text(&result).contains("invalid_input"),
        "{result:?}"
    );
    assert_eq!(b.s.cards.posted.lock().unwrap().len(), before, "零卡片");

    // 别的 Bot 写的：让另一个 Bot 装（它有自己的 outbox），这个 Bot 来更新。
    let other = b.other();
    let other_outbox = b.s.bus.plugins.app_data_dir(&other.id).join("outbox");
    fs::create_dir_all(other_outbox.join("theirs")).unwrap();
    let (services, x_wonton) = plain("app.agent.theirs", "0.1.0", "");
    fs::write(
        other_outbox.join("theirs/docker-compose.yml"),
        format!("name: app\n{services}\nx-wonton:\n{x_wonton}"),
    )
    .unwrap();
    fs::write(other_outbox.join("theirs/index.html"), "<h1>他们的</h1>").unwrap();
    let other_call = b.spawn_as(&other, INSTALL, json!({"dir": "theirs"}));
    let card = b.s.cards.wait_for(before + 1).await;
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let result = other_call.await.unwrap();
    assert!(!failed(&result), "{result:?}");

    let result = b.s.call(INSTALL, json!({"dir": "theirs"})).await;
    assert!(
        failed(&result) && text(&result).contains("invalid_input"),
        "{result:?}"
    );
    assert_eq!(b.s.cards.posted.lock().unwrap().len(), before + 1, "零卡片");
}
