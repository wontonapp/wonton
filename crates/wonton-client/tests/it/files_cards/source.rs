//! 卡片依据本地文件和来源状态：文件被系统清掉、变了、App 更新后换了目录都重新下；没连上服务器时手机上那份照常可开。

use super::*;

/// 文件被系统清掉了，就要重新下，不能打开一个不存在的路径。
#[tokio::test]
async fn a_downloaded_file_missing_from_disk_is_offered_again() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.pdf", b"abc", "v1");
    download(&world, &file).await;

    std::fs::remove_file(world.downloaded(&file, "a.pdf")).unwrap();
    assert_eq!(
        actions_of(&world, &file).await.tap,
        FileCardAction::Download
    );
}

/// 没连上家里的服务器，手机上有这份文件就照常给卡片：打开、分享都用不上网。选过“只清记录”的也算。
#[tokio::test]
async fn a_downloaded_file_still_has_a_card_without_the_connection() {
    let mut world = World::start().await;
    let kept = world.core.lock().serve("kept.pdf", b"abcd", "v1");
    download(&world, &kept).await;
    let cleared = world.core.lock().serve("cleared.pdf", b"abc", "v1");
    let record = download(&world, &cleared).await;
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::DismissTransfer {
                id: record.id,
                delete_local_file: false,
            },
        })
        .unwrap();

    // 家里的服务器没了，App 重开、连接信息也丢了：连不上，手机上的文件还在。
    world.stop_phone();
    world.stop_server();
    world.start_phone_without_home().await;
    assert_eq!(world.phone().home().proxy, None);
    for (file, name, source) in [
        (&kept, "kept.pdf", FileSource::Device),
        // 记录清掉了：名字和大小从下载目录里的文件来，来源问不到了。
        (&cleared, "cleared.pdf", FileSource::Unknown),
    ] {
        let card = world.phone().file_card(file.clone()).await;
        let FileCard::Ready { info } = card else {
            panic!("连不上也该有卡片：{card:?}");
        };
        assert_eq!(info.name, name);
        assert_eq!(info.source, source);
        let actions = world.phone().file_card_actions(info);
        assert_eq!(actions.tap, open_at(&world.downloaded(file, name)));
        assert_eq!(actions.open_elsewhere, None);
    }
}

/// 服务器上的文件改过后，手机上这份就是旧的：不再直接打开，给重新下载；重下完打开的就是新的。
#[tokio::test]
async fn a_downloaded_file_that_changed_at_home_is_downloaded_again() {
    let mut world = World::start().await;
    let file = world.core.lock().serve("a.txt", b"old-content", "v1");
    download(&world, &file).await;
    world
        .core
        .lock()
        .files
        .insert(file.to_string(), Served::new("a.txt", b"new-content", "v2"));

    // 重启后卡片重新问一遍：没有缓存的旧答案。
    world.restart_phone().await;
    assert_eq!(
        actions_of(&world, &file).await.tap,
        FileCardAction::Download,
        "打开是旧内容，改给重新下载"
    );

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
        .wait_transfer(|t| t.file.as_ref() == Some(&file) && t.state == TransferState::Done)
        .await;
    assert_eq!(
        actions_of(&world, &file).await.tap,
        open_at(&world.downloaded(&file, "a.txt"))
    );
    assert_eq!(
        std::fs::read(world.downloaded(&file, "a.txt")).unwrap(),
        b"new-content"
    );
}

/// iOS 上 App 更新后容器的路径会变，下载的文件要跟着找得到。
#[tokio::test]
async fn downloads_are_found_after_the_data_folder_moves() {
    let mut world = World::start().await;
    let file = world.core.lock().serve("a.pdf", b"abc", "v1");
    download(&world, &file).await;

    let (phone, moved) = world.move_phone_data("phone-after-update");
    let view = phone.transfers();
    let destination = view.downloaded[0].destination.as_deref().unwrap();
    assert!(Path::new(destination).starts_with(&moved), "{destination}");
    assert_eq!(std::fs::read(destination).unwrap(), b"abc");
}
