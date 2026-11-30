//! 很高或最高级：没变宽也每次发卡片，最高级的安装和更新都是两张卡。

use super::*;

/// 最高级：两张卡片。第一张批准、第二张没批之前没有副作用；第二张拒绝时什么都没装。
#[tokio::test]
async fn a_highest_permission_install_needs_both_cards() {
    let b = bench().await;
    let (services, x_wonton) = (
        "services:
  web:
    image: nginx:1.29-alpine
    init: true
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
",
        "  spec: '0.5'\n  id: app.agent.root\n  version: 0.1.0\n  kind: app\n  \
         title: {zh: 全能, en: Root}\n  description: {zh: 要 Docker, en: Needs Docker}\n  \
         permissions: [docker.socket]\n"
            .to_owned(),
    );
    b.write_package("root", services, &x_wonton);

    let call = b.s.spawn(INSTALL, json!({"dir": "root"}));
    let first = b.s.cards.wait_for(1).await;
    b.s.answer(&first.id, Answer::Approve).unwrap();
    // 第二张没批之前：什么都没装。
    let second = b.s.cards.wait_for(2).await;
    assert!(!b.installed("app.agent.root"), "第二张批准之前没有副作用");
    b.s.answer(&second.id, Answer::Reject).unwrap();
    let result = call.await.unwrap();
    assert!(failed(&result), "{result:?}");
    assert!(!b.installed("app.agent.root"));
    assert!(matches!(
        b.s.bus
            .confirmations()
            .card(&first.id)
            .map(|card| card.state),
        Some(ConfirmationState::Failed { .. })
    ));

    // 两张都同意才装上。
    let call = b.s.spawn(INSTALL, json!({"dir": "root"}));
    let first = b.s.cards.wait_for(3).await;
    b.s.answer(&first.id, Answer::Approve).unwrap();
    let second = b.s.cards.wait_for(4).await;
    b.s.answer(&second.id, Answer::Approve).unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");
    assert!(b.installed("app.agent.root"));
}

/// 很高或最高级：没变宽也每次发卡片；最高级的更新两张卡。
#[tokio::test]
async fn risky_updates_always_ask_even_without_widening() {
    let b = bench().await;
    let (services, x_wonton) = (
        "services:
  web:
    image: nginx:1.29-alpine
    init: true
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
",
        "  spec: '0.5'\n  id: app.agent.root\n  version: 0.1.0\n  kind: app\n  \
         title: {zh: 全能, en: Root}\n  description: {zh: 要 Docker, en: Needs Docker}\n  \
         permissions: [docker.socket]\n"
            .to_owned(),
    );
    b.write_package("root", services, &x_wonton);
    // 第一次：两张卡。
    let call = b.s.spawn(INSTALL, json!({"dir": "root"}));
    b.s.answer(&b.s.cards.wait_for(1).await.id, Answer::Approve)
        .unwrap();
    b.s.answer(&b.s.cards.wait_for(2).await.id, Answer::Approve)
        .unwrap();
    call.await.unwrap();

    // 内容变了、权限没变：更新仍然两张卡。
    let (services, x_wonton) = (
        "services:
  web:
    image: nginx:1.30-alpine
    init: true
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
",
        "  spec: '0.5'\n  id: app.agent.root\n  version: 0.1.1\n  kind: app\n  \
         title: {zh: 全能, en: Root}\n  description: {zh: 要 Docker, en: Needs Docker}\n  \
         permissions: [docker.socket]\n"
            .to_owned(),
    );
    b.write_package("root", services, &x_wonton);
    let call = b.s.spawn(INSTALL, json!({"dir": "root"}));
    b.s.answer(&b.s.cards.wait_for(3).await.id, Answer::Approve)
        .unwrap();
    b.s.answer(&b.s.cards.wait_for(4).await.id, Answer::Approve)
        .unwrap();
    let result = call.await.unwrap();
    assert!(!failed(&result), "{result:?}");
    assert!(b.installed("app.agent.root"));
}
