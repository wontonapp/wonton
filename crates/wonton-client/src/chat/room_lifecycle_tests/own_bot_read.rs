//! 本人 Bot 取数：前台重发读取并清掉旧问题；读写跨注销和上一轮前台都不能回写。

use super::common::*;

#[tokio::test]
async fn foregrounded_reissues_the_own_bot_read_and_clears_a_stale_problem() {
    let (chat, _dir) = rig();
    let (base, core, server) = own_bot_core(
        own_bot_body("app.http", "http-bot", "@http-bot:test", "!http:test"),
        Value::Null,
    )
    .await;
    install_own_bot_fetch(&chat, &base);
    let expected = own_bot_identity("app.http", "http-bot", "@http-bot:test", "!http:test");
    let mut watch = chat.bots.view.subscribe();
    let initial_epoch = crate::chat::lock(&chat.bots.own_epoch).current();
    chat.bots
        .publish_own_private_bot(initial_epoch, Err(own_bot_problem()));
    assert!(watch.borrow_and_update().own_private_bot_problem.is_some());

    // 成功来自响应本身：foregrounded 发出 GET，测试不再手工 publish。
    let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
    *core.entered.lock().unwrap() = Some(entered_tx);
    chat.bots.foregrounded();
    tokio::time::timeout(Duration::from_secs(10), entered_rx)
        .await
        .expect("foreground did not send the private bot GET")
        .unwrap();
    assert_eq!(core.requests.load(Ordering::SeqCst), 1);

    wait_own_bot(&mut watch, &expected).await;
    let view = watch.borrow_and_update();
    assert!(view.own_private_bot_problem.is_none());

    let retry_epoch = crate::chat::lock(&chat.bots.own_epoch).current();
    assert!(retry_epoch > initial_epoch);
    assert_eq!(
        crate::chat::lock(&chat.bots.own_epoch).current(),
        retry_epoch
    );
    server.abort();
}

#[tokio::test]
async fn a_foregrounded_read_in_flight_at_logout_cannot_write_back_its_old_identity() {
    let (chat, _dir) = rig();
    let (base, core, server) = own_bot_core(
        own_bot_body("app.old", "old-bot", "@old-bot:test", "!old:test"),
        own_bot_body("app.new", "new-bot", "@new-bot:test", "!new:test"),
    )
    .await;
    install_own_bot_fetch(&chat, &base);
    let _old = own_bot_identity("app.old", "old-bot", "@old-bot:test", "!old:test");
    let new = own_bot_identity("app.new", "new-bot", "@new-bot:test", "!new:test");
    let mut watch = chat.bots.view.subscribe();
    // 完成回执给第一笔（旧）取数：spawn_own_bot_fetch 一次性取走，发布闸门判定完发。
    let (old_done_tx, old_done_rx) = tokio::sync::oneshot::channel();
    *crate::chat::lock(&chat.bots.own_bot_fetch_done) = Some(old_done_tx);

    // 第一笔取数卡在响应前；接缝下 refresh 恒走取数分支，注销本身也会再发一笔。
    let (release_tx, release_rx) = tokio::sync::oneshot::channel();
    *core.release_first.lock().unwrap() = Some(release_rx);
    let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
    *core.entered.lock().unwrap() = Some(entered_tx);
    chat.bots.foregrounded();
    tokio::time::timeout(Duration::from_secs(10), entered_rx)
        .await
        .expect("first read did not arrive")
        .unwrap();

    // 注销本身也会按新代再发一笔取数。
    chat.bots.set_session(None);
    wait_own_bot(&mut watch, &new).await;
    assert_eq!(core.requests.load(Ordering::SeqCst), 2);

    // 放行迟到的旧响应：它的代已作废，不得覆盖新读取。等旧任务的完成回执，
    // 证明它已经走过发布闸门（闸门判定完才发），再断言双槽仍是新读取的。
    release_tx.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), old_done_rx)
        .await
        .expect("old fetch did not reach the publish gate")
        .unwrap();
    // 旧任务过闸门后不得再发第 3 笔：累计仍应是前台 1 + 注销 1。
    assert_eq!(core.requests.load(Ordering::SeqCst), 2);
    let view = watch.borrow_and_update();
    assert_eq!(view.own_private_bot, Some(new));
    assert!(view.own_private_bot_problem.is_none());
    server.abort();
}

#[tokio::test]
async fn a_paused_logout_cannot_clear_the_read_of_the_session_that_replaced_it() {
    let (chat, _dir) = rig();
    let (base, core, server) = own_bot_core(
        own_bot_body("app.other", "other-bot", "@other-bot:test", "!other:test"),
        Value::Null,
    )
    .await;
    let ready = own_bot_identity("app.other", "other-bot", "@other-bot:test", "!other:test");
    let mut watch = chat.bots.view.subscribe();
    let bots = chat.bots.clone();

    // 注销的 None 清槽在检查发布资格前暂停（接缝也在入口之后才装，不劫持这次调用）。
    let (captured_tx, captured_rx) = tokio::sync::oneshot::channel();
    let (resume_tx, resume_rx) = std::sync::mpsc::channel();
    crate::chat::lock(&bots.own_epoch).before_refresh = Some(Box::new(move || {
        captured_tx.send(()).unwrap();
        resume_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("old None refresh was not released");
    }));
    let old_bots = bots.clone();
    let pending = tokio::task::spawn_blocking(move || old_bots.set_session(None));
    tokio::time::timeout(Duration::from_secs(10), captured_rx)
        .await
        .expect("set_session did not capture its None refresh")
        .unwrap();

    // 暂停期间新会话的读取已经落地（接缝取数）。
    install_own_bot_fetch(&chat, &base);
    let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
    *core.entered.lock().unwrap() = Some(entered_tx);
    chat.bots.foregrounded();
    tokio::time::timeout(Duration::from_secs(10), entered_rx)
        .await
        .expect("replacement read did not send")
        .unwrap();
    wait_own_bot(&mut watch, &ready).await;

    // 放行过期的旧 None 清槽：它不得清掉新读取。
    resume_tx.send(()).unwrap();
    pending.await.unwrap();
    assert_eq!(
        watch.borrow_and_update().own_private_bot,
        Some(ready.clone())
    );
    assert!(watch.borrow().own_private_bot_problem.is_none());
    assert_eq!(core.requests.load(Ordering::SeqCst), 1);
    server.abort();
}

#[tokio::test]
async fn a_result_left_over_from_the_previous_foreground_cannot_write_back() {
    let chat = rig().0;
    let mut watch = chat.bots.view.subscribe();
    let before = crate::chat::lock(&chat.bots.own_epoch).current();
    chat.bots.foregrounded();
    chat.bots
        .publish_own_private_bot(before, Ok(own_bot_ready()));
    let view = watch.borrow_and_update();
    assert!(view.own_private_bot.is_none());
    assert!(view.own_private_bot_problem.is_none());
}

#[tokio::test]
async fn foregrounded_without_a_session_clears_both_own_bot_slots() {
    let chat = rig().0;
    let mut watch = chat.bots.view.subscribe();
    let epoch = crate::chat::lock(&chat.bots.own_epoch).current();
    chat.bots
        .publish_own_private_bot(epoch, Ok(own_bot_ready()));
    assert!(watch.borrow_and_update().own_private_bot.is_some());

    chat.bots.foregrounded();
    let view = watch.borrow_and_update();
    assert!(view.own_private_bot.is_none());
    assert!(view.own_private_bot_problem.is_none());
}
