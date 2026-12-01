//! 换会话、换服务器时的代际交接：旧作用域的迟到结果、暂停中的前台和注销都不能改动新作用域。

use super::common::*;

#[tokio::test]
async fn late_own_private_bot_result_is_dropped_after_session_change() {
    let chat = rig().0;
    let mut watch = chat.bots.view.subscribe();
    let stale = crate::chat::lock(&chat.bots.own_epoch).current();
    chat.bots.set_session(None);
    watch.borrow_and_update();
    chat.bots
        .publish_own_private_bot(stale, Ok(own_bot_ready()));
    assert_eq!(watch.borrow_and_update().own_private_bot, None);

    let current = crate::chat::lock(&chat.bots.own_epoch).current();
    chat.bots
        .publish_own_private_bot(current, Ok(own_bot_ready()));
    assert!(matches!(
        watch.borrow_and_update().own_private_bot,
        Some(wonton_protocol::OwnPrivateBotView::Ready { .. })
    ));
}

#[tokio::test]
async fn task_that_already_upgraded_cannot_publish_after_the_link_is_dropped() {
    let chat = rig().0;
    let bots = chat.bots.clone();
    let mut watch = bots.view.subscribe();
    let stale = crate::chat::lock(&bots.own_epoch).current();
    // Drop 只退役、不清共享快照：没有新作用域写入时槽保持初始 None，迟到结果仍被拒。
    drop(chat);
    bots.publish_own_private_bot(stale, Ok(own_bot_ready()));
    assert_eq!(watch.borrow_and_update().own_private_bot, None);
}

#[tokio::test]
async fn reused_channel_ignores_a_result_of_the_previous_server() {
    let chat = rig().0;
    let bots = chat.bots.clone();
    let sender = bots.view.clone();
    let mut watch = sender.subscribe();
    let stale = crate::chat::lock(&bots.own_epoch).current();
    // 换服务器时 scope 先撤旧资格、复用同一 sender 写入新作用域的初始值，旧链接随后才析构。
    let mut new_scope = watch.borrow().clone();
    chat.abandon_own_private_bot();
    let retired = crate::chat::lock(&bots.own_epoch).current();
    new_scope.own_private_bot = Some(new_scope_bot());
    new_scope.own_private_bot_problem = Some(own_bot_problem());
    sender.send_replace(new_scope);
    // 旧代的结果被拒，新作用域写下的身份与问题原样保留，不被旧 Ready 覆盖。
    bots.publish_own_private_bot(stale, Ok(own_bot_ready()));
    assert_new_scope_preserved(&mut watch, "after stale publish");
    // 新作用域已写入自己的身份；旧链接还没 Drop，它的前台／换会话都不能再清新槽。
    chat.bots.foregrounded();
    chat.bots.set_session(None);
    assert_new_scope_preserved(&mut watch, "after old foreground and set_session");
    assert_eq!(crate::chat::lock(&bots.own_epoch).current(), retired);
    // Drop 也只退役、不清共享快照：新作用域的身份保持。
    drop(chat);
    bots.publish_own_private_bot(stale, Ok(own_bot_ready()));
    assert_new_scope_preserved(&mut watch, "after Drop and late publish");
}

#[tokio::test]
async fn a_foreground_paused_across_the_server_switch_cannot_touch_the_new_scope() {
    let chat = rig().0;
    let bots = chat.bots.clone();
    let sender = bots.view.clone();
    let mut watch = sender.subscribe();
    // 旧作用域先完成一次真实捕获。会话是 None：Bots::new 的正常初始状态，也是切服时旧链接的常态。
    chat.bots.foregrounded();
    let captured = crate::chat::lock(&bots.own_epoch).current();

    // F4 的交错：旧链接的前台调用在捕获之后、写槽之前受控暂停（旧 Arc 还在手上），
    // abandon 和新作用域写初始值都在暂停期间完成。
    let (gate_tx, gate_rx) = tokio::sync::oneshot::channel();
    let paused_bots = bots.clone();
    let paused = tokio::spawn(async move {
        gate_rx.await.unwrap();
        paused_bots.foregrounded();
    });
    chat.abandon_own_private_bot();
    let mut new_scope = watch.borrow().clone();
    new_scope.own_private_bot = Some(new_scope_bot());
    new_scope.own_private_bot_problem = Some(own_bot_problem());
    sender.send_replace(new_scope);

    // 放行同一次前台调用，让它在交接后跑完：不得再发号，也不得清新作用域的双槽。
    gate_tx.send(()).unwrap();
    paused.await.unwrap();
    assert_new_scope_preserved(&mut watch, "paused case 1");

    // 注销路径的 set_session(None) 在交接后跑完。它同步执行，发号与清槽之间没有可挂起的点，
    // 用捕获的旧代把同一条真实清槽路径继续走完，也不得清。
    bots.set_session(None);
    bots.refresh_own_private_bot(None, captured);
    assert_new_scope_preserved(&mut watch, "paused case 2");

    // 旧链接 Drop 在后：迟到的结果同样被拒。
    drop(chat);
    bots.publish_own_private_bot(captured, Ok(own_bot_ready()));
    assert_new_scope_preserved(&mut watch, "paused case 3");
}

#[tokio::test]
async fn set_session_none_paused_after_capture_preserves_the_new_scope() {
    let (chat, _dir) = rig();
    let bots = chat.bots.clone();
    let mut watch = bots.view.subscribe();
    let (captured_tx, captured_rx) = tokio::sync::oneshot::channel();
    let (resume_tx, resume_rx) = std::sync::mpsc::channel();
    crate::chat::lock(&bots.own_epoch).before_refresh = Some(Box::new(move || {
        captured_tx.send(()).unwrap();
        resume_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("old None refresh was not released");
    }));
    let old_bots = bots.clone();
    let pending = tokio::task::spawn_blocking(move || old_bots.set_session(None));
    tokio::time::timeout(std::time::Duration::from_secs(10), captured_rx)
        .await
        .expect("set_session did not capture its None refresh")
        .unwrap();

    // 同一次 set_session 已替换会话并配发代号，但它的 None 清槽尚未检查发布资格。
    chat.abandon_own_private_bot();
    let mut new_scope = watch.borrow().clone();
    new_scope.own_private_bot = Some(new_scope_bot());
    new_scope.own_private_bot_problem = Some(own_bot_problem());
    bots.view.send_replace(new_scope);
    resume_tx.send(()).unwrap();
    pending.await.unwrap();
    assert_new_scope_preserved(&mut watch, "after captured None refresh completed");

    bots.foregrounded();
    assert_new_scope_preserved(&mut watch, "after retired foregrounded");
    bots.set_session(None);
    assert_new_scope_preserved(&mut watch, "after retired set_session");
    drop(chat);
    assert_new_scope_preserved(&mut watch, "after old link Drop");
}
