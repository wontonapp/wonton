//! 传输上的按钮和房间列表：按状态给按钮，别的房间只列出了问题的上传。

use super::*;

#[tokio::test]
async fn each_transfer_says_which_buttons_it_has() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.pdf", b"abc", "v1");
    let done = download(&world, &file).await;
    assert_eq!(
        done.actions,
        [
            TransferAction::Open,
            TransferAction::Share,
            TransferAction::DismissDownloaded
        ]
    );
    assert_eq!(world.phone().transfers().active, []);
    assert_eq!(world.phone().transfers().downloaded, [done]);

    let held = world
        .core
        .lock()
        .serve("b.pdf", &source_bytes(4 * MIB), "v1");
    world.core.lock().hold_download_after = Some(MIB);
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::DownloadFile {
                id: held,
                room: "!bot:home".into(),
            },
        })
        .unwrap();
    let running = world.phone().transfers().active.pop().unwrap();
    assert_eq!(running.actions, [TransferAction::Cancel]);
}

/// 发到别的房间的上传，进行中的只在目标房间列。
#[tokio::test]
async fn a_running_upload_is_listed_only_in_its_room() {
    let world = World::start().await;
    let source = world.write("a.mp4", &source_bytes(1024));
    world.core.lock().hold_patch_after = Some(512);
    world.phone().dispatch(room_upload(&source)).unwrap();
    world.wait_core(|core| core.uploaded_bytes() >= 512).await;
    let elsewhere = world.phone().room_transfers("!other:home".to_owned());
    assert!(elsewhere.here.is_empty() && elsewhere.elsewhere.is_empty());
    assert_eq!(
        world
            .phone()
            .room_transfers("!bot:home".to_owned())
            .here
            .len(),
        1
    );
}

/// 出了问题的每个房间都列，不然主人不知道 Bot 没收到。这里的聊天没登录，发不出去，也没有房间列表。
#[tokio::test]
async fn an_upload_whose_link_was_not_sent_is_listed_outside_its_room() {
    let world = World::start().await;
    let source = world.write("a.mp4", &source_bytes(1024));
    world.phone().dispatch(room_upload(&source)).unwrap();
    let transfer = world
        .wait_transfer(|t| matches!(t.state, TransferState::LinkNotSent { .. }))
        .await;
    let elsewhere = world.phone().room_transfers("!other:home".to_owned());
    assert!(elsewhere.here.is_empty());
    assert_eq!(elsewhere.elsewhere[0].transfer.id, transfer.id);
    assert_eq!(elsewhere.elsewhere[0].room_name, None);
    let home = world.phone().room_transfers("!bot:home".to_owned());
    assert_eq!(home.here[0].id, transfer.id);
    assert!(home.elsewhere.is_empty());
}

/// 下载完的只在触发它的房间列，别的房间不显示，免得以为当前聊天发生了下载。
#[tokio::test]
async fn a_finished_download_is_listed_only_in_its_room() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.jpg", &source_bytes(1024), "v1");
    download(&world, &file).await;
    let home = world.phone().room_transfers("!bot:home".to_owned());
    assert_eq!(home.downloaded.len(), 1);
    assert_eq!(home.downloaded[0].file, Some(file));
    let elsewhere = world.phone().room_transfers("!other:home".to_owned());
    assert!(elsewhere.downloaded.is_empty() && elsewhere.here.is_empty());
}
