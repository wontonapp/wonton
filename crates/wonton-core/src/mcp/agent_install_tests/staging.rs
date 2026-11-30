//! 确认期间改目录只装确认时那份；新提交替换旧的，旧卡片作废。

use super::*;

/// 确认期间改目录：装上的还是确认时的那份（暂存的包）。
#[tokio::test]
async fn what_the_owner_approved_is_what_installs() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);
    b.write("hello", "index.html", "<h1>确认时</h1>");

    let call = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let card = b.s.cards.wait_for(1).await;
    // 确认期间改了目录：不影响装上的那份。
    b.write("hello", "index.html", "<h1>确认之后改的</h1>");
    b.s.answer(&card.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");
    assert!(b.installed("app.agent.hello"));
    let record =
        b.s.bus
            .plugins
            .installed_record(&PluginId::parse("app.agent.hello").unwrap())
            .unwrap()
            .unwrap();
    let files = record.files.get("index.html").unwrap();
    assert_eq!(files, "<h1>确认时</h1>".as_bytes());
}

/// 新提交替换旧的：旧调用返回“被取代”的错误，旧卡片变成被取代，只有新的能批。
#[tokio::test]
async fn a_new_submission_supersedes_the_old_one() {
    let b = bench().await;
    let (services, x_wonton) = plain("app.agent.hello", "0.1.0", "");
    b.write_package("hello", services, &x_wonton);

    let first = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let old_card = b.s.cards.wait_for(1).await;
    let second = b.s.spawn(INSTALL, json!({"dir": "hello"}));
    let new_card = b.s.cards.wait_for(2).await;

    // 旧的那次调用拿到能分清的错误，旧卡片被取代。
    let result = first.await.unwrap();
    assert!(failed(&result), "{result:?}");
    assert!(text(&result).contains("取代"), "{result:?}");
    assert!(matches!(
        b.s.bus
            .confirmations()
            .card(&old_card.id)
            .map(|card| card.state),
        Some(ConfirmationState::Failed { .. })
    ));

    // 只有新的能批。
    b.s.answer(&old_card.id, Answer::Approve).unwrap_err();
    b.s.answer(&new_card.id, Answer::Approve).unwrap();
    let result = second.await.unwrap();
    assert!(!failed(&result), "{result:?}");
    assert!(b.installed("app.agent.hello"));
}
