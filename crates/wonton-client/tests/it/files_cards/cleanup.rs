//! 清理：取消和带删除的清理不留空目录，改名后重下清掉旧名字，下载完的不会自己从列表里消失。

use super::*;

/// 清理、取消、改名后重下，`downloads/<编号>/` 里不留没人认领的东西。
#[tokio::test]
async fn cleaning_up_a_download_leaves_no_folder_behind() {
    let world = World::start().await;
    let folder = |file: &wonton_client::FileId| {
        world
            .downloaded(file, "a.mov")
            .parent()
            .unwrap()
            .to_path_buf()
    };

    // 取消下载：半截的连目录一起删。
    let file = world
        .core
        .lock()
        .serve("a.mov", &source_bytes(4 * MIB), "v1");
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
    let part = world.downloaded(&file, "a.mov.part");
    world
        .wait_until(|| part.metadata().is_ok_and(|meta| meta.len() == MIB as u64))
        .await;
    let id = world
        .phone()
        .transfers()
        .active
        .iter()
        .find(|t| t.file.as_ref() == Some(&file))
        .unwrap()
        .id
        .clone();
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::CancelTransfer { id },
        })
        .unwrap();
    world.wait_until(|| !folder(&file).exists()).await;

    // 带删除的清理：整个目录一起删。
    world.core.lock().hold_download_after = None;
    let file = world.core.lock().serve("a.mov", &source_bytes(MIB), "v1");
    download(&world, &file).await;
    assert!(folder(&file).exists());
    let id = world.phone().transfers().downloaded[0].id.clone();
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::DismissTransfer {
                id,
                delete_local_file: true,
            },
        })
        .unwrap();
    world.wait_until(|| !folder(&file).exists()).await;

    // 服务器上的文件改了名，重下一次：旧名字的文件没有入口，一起清掉。
    let file = world.core.lock().serve("old.mov", b"abc", "v1");
    download(&world, &file).await;
    world
        .core
        .lock()
        .files
        .insert(file.to_string(), Served::new("new.mov", b"abcdef", "v2"));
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
    let left: Vec<_> = std::fs::read_dir(folder(&file))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, ["new.mov"], "旧名字的文件没有入口，不留着");
    assert_eq!(
        std::fs::read(world.downloaded(&file, "new.mov")).unwrap(),
        b"abcdef"
    );
}

#[tokio::test]
async fn dismissing_only_the_record_keeps_the_file_openable() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.pdf", b"abc", "v1");
    let done = download(&world, &file).await;
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::DismissTransfer {
                id: done.id,
                delete_local_file: false,
            },
        })
        .unwrap();
    assert_eq!(world.phone().transfers().downloaded, []);
    let path = world.downloaded(&file, "a.pdf");
    assert_eq!(std::fs::read(&path).unwrap(), b"abc");
    assert_eq!(actions_of(&world, &file).await.tap, open_at(&path));
}

#[tokio::test]
async fn dismissing_with_the_file_frees_the_phone() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.pdf", b"abc", "v1");
    let done = download(&world, &file).await;
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::DismissTransfer {
                id: done.id,
                delete_local_file: true,
            },
        })
        .unwrap();
    assert_eq!(world.phone().transfers().downloaded, []);
    let path = world.downloaded(&file, "a.pdf");
    assert!(!path.parent().unwrap().exists());
    assert_eq!(
        actions_of(&world, &file).await.tap,
        FileCardAction::Download
    );
    assert!(world.core.lock().deleted.is_empty(), "服务器上的文件不动");
}

/// 下载完的是主人手机上的文件，不因为下得多就自己从列表里消失：消失了就没有入口清理了。上传完的只留最近的。
#[tokio::test]
async fn finished_downloads_stay_until_the_owner_clears_them() {
    let world = World::start().await;
    let source = world.write("a.mp4", b"abc");
    for _ in 0..52 {
        world
            .phone()
            .dispatch(Action::Files {
                action: wonton_protocol::FileAction::UploadFile {
                    source: UploadSource::Path {
                        path: source.to_str().unwrap().to_owned(),
                    },
                    name: "a.mp4".to_owned(),
                    mime_type: None,
                    room: None,
                },
            })
            .unwrap();
        world
            .wait_until(|| world.phone().transfers().active.is_empty())
            .await;
    }
    assert!(world.phone().transfers().uploaded.len() < 52);

    for seed in 0..52 {
        let file = world
            .core
            .lock()
            .serve(&format!("{seed}.pdf"), b"abc", "v1");
        download(&world, &file).await;
    }
    assert_eq!(world.phone().transfers().downloaded.len(), 52);
}
