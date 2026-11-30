//! 安装和更新的卡片只有装/不装，放行时段和一律允许都不放宽；卡片带 plugin_id。

use super::*;

/// 安装和更新的卡片（含最高级的第二张）只有“装/不装”两个选择，没有放宽；主人开了放行时段、
/// 把工具设成“一律允许”之后，安装、变宽的更新和最高级的更新都还是要主人点。
#[tokio::test]
async fn a_window_and_always_allow_do_not_relax_installs() {
    let b = bench().await;
    let only_yes_no = |card: &wonton_protocol::ConfirmationCard| {
        let answers: Vec<_> = card.choices.iter().map(|c| c.answer).collect();
        assert_eq!(
            answers,
            vec![Answer::Approve, Answer::Reject],
            "{}",
            card.title
        );
    };
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);
    // 先开一个放行时段：对会改数据的插件工具回答“N 分钟内都允许”，并把工具设成一律允许。
    let call = b.s.spawn("app-example-notes__delete", json!({"name": "x"}));
    let card = b.s.cards.wait_for(1).await;
    assert!(
        card.choices.iter().any(|c| c.answer == Answer::AllowWindow),
        "工具卡能开放行时段",
    );
    b.s.answer(&card.id, Answer::AllowWindow).unwrap();
    call.await.unwrap();
    b.s.bus
        .change_tool_policy(
            super::PolicyChange::Always {
                plugin: "app.example.notes",
                caller: "com.example.agent",
            },
            true,
            "owner",
        )
        .unwrap();

    // 第一次安装照旧要卡片，也只有装/不装。
    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(2).await;
    only_yes_no(&card);
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");

    // 权限变宽的更新照旧要卡片。
    let (services, x_wonton) = plain("app.agent.hello", "0.2.0", "storage.share.documents:read");
    b.write_package("hello", services, &x_wonton);
    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(3).await;
    only_yes_no(&card);
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");

    // 最高级的更新：两张卡，都没有放宽。
    let (services, x_wonton) = plain_root("app.agent.hello", "0.3.0");
    b.write_package("hello", services, &x_wonton);
    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(4).await;
    only_yes_no(&card);
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let card = b.s.cards.wait_for(5).await;
    only_yes_no(&card);
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");
}

/// 卡片上有 plugin_id，壳好画“打开”“放到底栏”。
#[tokio::test]
async fn install_cards_carry_the_plugin_id() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);
    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(1).await;
    assert_eq!(card.plugin_id.as_deref(), Some("app.agent.hello"));
    b.s.answer(&card.id, Answer::Approve).unwrap();
    call.await.unwrap();

    // id 路径的卡片也填。
    let call = b.s.spawn(INSTALL, json!({"id": "app.example.journal"}));
    let card = b.s.cards.wait_for(2).await;
    assert_eq!(card.plugin_id.as_deref(), Some("app.example.journal"));
    b.s.answer(&card.id, Answer::Approve).unwrap();
    call.await.unwrap();
}
