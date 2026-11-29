//! 失败的下载能重试；不欠链接的传输上点重发什么都不做。

use super::*;

#[tokio::test]
async fn a_failed_download_can_be_tried_again() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.pdf", b"abc", "v1");
    let info = info(&world, file.clone()).await;
    world.core.lock().files.clear();
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::DownloadFile {
                id: file.clone(),
                room: "!bot:home".into(),
            },
        })
        .unwrap();
    world
        .wait_transfer(|t| matches!(t.state, TransferState::Failed { .. }))
        .await;

    let actions = world.phone().file_card_actions(info);
    assert_eq!(actions.tap, FileCardAction::Download);
    assert!(matches!(
        actions.download.unwrap().state,
        TransferState::Failed {
            reason: FileFailure::FileUnknown,
            ..
        }
    ));
}

/// 不欠链接的传输上点重发：不算错（壳不弹窗），什么都不做；再跑一遍会重复副作用（带房间的上传多发一条链接）。
#[tokio::test]
async fn only_a_link_that_was_not_sent_can_be_resent() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.pdf", b"abc", "v1");
    let done = download(&world, &file).await;
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::ResendFileLink {
                id: done.id.clone(),
            },
        })
        .unwrap();
    assert_eq!(world.phone().transfers().downloaded, [done], "什么都不做");
}
