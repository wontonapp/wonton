//! 更新：权限没变宽时零卡片、有审计、归属还在；主人打开“每次都问”后照常发卡片。

use super::*;

/// 更新：权限没变宽时零卡片、有审计、记录已更新，归属还在；变宽时卡片只列新增的项。
#[tokio::test]
async fn an_update_without_new_permissions_skips_the_card() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);
    b.write("hello", "index.html", "<h1>一</h1>");
    b.installed_with_answer("hello", 1, Answer::Approve).await;
    let writer = b.writer("app.agent.hello").unwrap();

    // 同版本、内容不同：直接更新，零卡片，有审计。
    b.write("hello", "index.html", "<h1>二</h1>");
    let before = b.s.cards.posted.lock().unwrap().len();
    let result = b.s.call(INSTALL, json!({"dir": "hello"})).await;
    assert!(!failed(&result), "{result:?}");
    assert_eq!(b.s.cards.posted.lock().unwrap().len(), before, "零卡片");
    let audit = b.s.audit();
    assert_eq!(audit.last().unwrap()["decision"], "allowed");
    let record =
        b.s.bus
            .plugins
            .installed_record(&PluginId::parse("app.agent.hello").unwrap())
            .unwrap()
            .unwrap();
    assert_eq!(
        record.files.get("index.html").unwrap(),
        "<h1>二</h1>".as_bytes()
    );
    assert_eq!(
        b.writer("app.agent.hello").unwrap().plugin_id,
        writer.plugin_id
    );

    // 摘要相同：报没有变化。
    let result = b.s.call(INSTALL, json!({"dir": "hello"})).await;
    assert!(
        failed(&result) && text(&result).contains("没有变化"),
        "{result:?}"
    );
    assert_eq!(b.s.cards.posted.lock().unwrap().len(), before);

    // 权限变宽：卡片只列新增的项（documents 是新增的；已授的 tools 不再列）。
    let (services, x_wonton) = plain(
        "app.agent.hello",
        "0.2.0",
        "tools, storage.share.documents:read",
    );
    b.write_package("hello", services, &x_wonton);
    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(2).await;
    let joined = card
        .lines
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(joined.contains("documents"), "{joined}");
    assert!(joined.contains("工具"), "{joined}");
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");
    assert!(b.writer("app.agent.hello").is_some(), "更新后归属还在");
}

/// 主人打开“每次都问”后，权限没变宽的更新也发卡片。
#[tokio::test]
async fn ask_every_update_brings_the_card_back() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);
    b.installed_with_answer("hello", 1, Answer::Approve).await;

    let id = PluginId::parse("app.agent.hello").unwrap();
    let langs = Languages::from_header(Some("zh"));
    b.s.manager.set_ask_every_update(&id, true, &langs).unwrap();

    b.write("hello", "index.html", "<h1>三</h1>");
    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(2).await;
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");
}
