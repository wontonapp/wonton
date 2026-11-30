//! 第一次装要主人确认，批准后记下写的 Bot、按本地信任装；id/dir 参数和路径规则。

use super::*;

/// 第一次装：有卡片；批准后 written_by 是这个 Bot，trust 是 Local，origin 为空；拒绝则什么都没装。
#[tokio::test]
async fn a_first_install_needs_the_owner_and_records_the_writer() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);

    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(1).await;
    assert!(
        b.s.manager
            .list()
            .iter()
            .all(|p| p.id.as_str() != "app.agent.hello")
    );
    b.s.answer(&card.id, Answer::Reject).unwrap();
    let result = call.await.unwrap();
    assert!(failed(&result), "{result:?}");
    assert!(!b.installed("app.agent.hello"));
    assert_eq!(b.writer("app.agent.hello"), None);
    assert!(
        b.s.cards.posted.lock().unwrap().len() == 1,
        "拒绝后没有新卡片"
    );

    // 再来一次，这次批准。
    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(2).await;
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");
    assert!(b.installed("app.agent.hello"));
    let writer = b.writer("app.agent.hello").unwrap();
    assert_eq!(writer.plugin_id, "com.example.agent");
    assert_eq!(writer.title, "测试 Bot");
    let langs = Languages::from_header(Some("zh"));
    let plugin =
        b.s.manager
            .installed_plugin(&PluginId::parse("app.agent.hello").unwrap(), &langs)
            .unwrap();
    assert_eq!(plugin.trust, PluginTrust::Local);
    let record =
        b.s.bus
            .plugins
            .installed_record(&PluginId::parse("app.agent.hello").unwrap())
            .unwrap()
            .unwrap();
    assert!(record.origin.is_none());
}

/// id 和 dir 同时给、都不给：invalid_input，零卡片。
#[tokio::test]
async fn id_and_dir_are_either_both_or_neither() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);
    let before = b.s.cards.posted.lock().unwrap().len();
    for args in [
        json!({"id": "app.example.journal", "dir": "hello"}),
        json!({}),
    ] {
        let result = b.s.call(INSTALL, args).await;
        assert!(
            failed(&result) && text(&result).contains("invalid_input"),
            "{result:?}"
        );
    }
    assert_eq!(b.s.cards.posted.lock().unwrap().len(), before, "零卡片");
}

/// 路径规则和 check_plugin 同一套：软链接的目录被拒，零卡片。
#[tokio::test]
async fn a_symlinked_directory_is_refused() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("real", services, &x_wonton);
    #[cfg(unix)]
    std::os::unix::fs::symlink(b.outbox.join("real"), b.outbox.join("alias")).unwrap();
    let before = b.s.cards.posted.lock().unwrap().len();
    let result = b.s.call(INSTALL, json!({"dir": "alias"})).await;
    assert!(
        failed(&result) && text(&result).contains("permission_denied"),
        "{result:?}"
    );
    assert_eq!(b.s.cards.posted.lock().unwrap().len(), before, "零卡片");
}
