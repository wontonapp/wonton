//! 卡片上的按钮：音视频边下边播旁边给下载，其他文件下载后交给系统打开。

use super::*;

/// 音视频默认边下边播，旁边能下载后用其他 App 打开。
#[tokio::test]
async fn audio_and_video_play_and_can_open_elsewhere() {
    let mut world = World::start().await;
    let file = world
        .core
        .lock()
        .serve("a.mp4", &source_bytes(4 * MIB), "v1");

    let before = actions_of(&world, &file).await;
    assert_eq!(before.tap, FileCardAction::Play);
    assert_eq!(before.open_elsewhere, Some(FileCardAction::Download));
    assert_eq!(before.download, None);

    world.core.lock().hold_download_after = Some(MIB);
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::DownloadFile {
                id: file.clone(),
                room: "!bot:home".into(),
            },
        })
        .unwrap();
    let during = actions_of(&world, &file).await;
    assert_eq!(during.tap, FileCardAction::Play, "下载的时候也能放");
    assert_eq!(during.open_elsewhere, Some(FileCardAction::Wait));
    assert!(during.download.is_some());

    // 下完了就用手上这份：不用走隧道，走中继也不用等。半截的接着下（假的核心停住不发了，重开手机走续传）。
    let part = world.downloaded(&file, "a.mp4.part");
    world
        .wait_until(|| part.metadata().is_ok_and(|meta| meta.len() == MIB as u64))
        .await;
    world.restart_phone().await;
    let done = world
        .wait_transfer(|t| t.file.as_ref() == Some(&file) && t.state == TransferState::Done)
        .await;
    assert_eq!(
        std::fs::read(world.downloaded(&file, "a.mp4")).unwrap(),
        source_bytes(4 * MIB),
        "接上的半截和先传的拼成完整的"
    );
    let after = actions_of(&world, &file).await;
    assert_eq!(after.tap, open_at(&world.downloaded(&file, "a.mp4")));
    assert_eq!(after.open_elsewhere, None, "点卡片就是打开，不用另给按钮");
    assert_eq!(after.download, Some(done));
}

/// 不是音视频的文件：下载后交给系统打开。
#[tokio::test]
async fn other_files_download_and_then_open() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.pdf", b"abc", "v1");

    let before = actions_of(&world, &file).await;
    assert_eq!(before.tap, FileCardAction::Download);
    assert_eq!(before.open_elsewhere, None);

    let done = download(&world, &file).await;
    let after = actions_of(&world, &file).await;
    assert_eq!(after.tap, open_at(&world.downloaded(&file, "a.pdf")));
    assert_eq!(after.download, Some(done));
}
