//! 上传的链接没发出、失败和不发了：字节已经传完的不重传，只补链接，原文件不归我们删。

use super::*;

/// 这里的聊天没登录，发不出去。文件已经传完：不算失败，不重传，也不一直试。
#[tokio::test]
async fn a_link_that_was_not_sent_is_marked_and_only_the_link_is_resent() {
    let mut world = World::start().await;
    let bytes = source_bytes(MIB);
    let source = world.write("a.mp4", &bytes);
    world.phone().dispatch(room_upload(&source)).unwrap();
    let transfer = world
        .wait_transfer(|t| matches!(t.state, TransferState::LinkNotSent { .. }))
        .await;
    let file = transfer.file.clone().expect("字节传完了");
    assert_eq!(transfer.transferred_bytes, bytes.len() as u64);
    assert_eq!(
        transfer.actions,
        [TransferAction::ResendLink, TransferAction::StopSending]
    );
    assert_eq!(transfer.room.as_deref(), Some("!bot:home"));
    assert_eq!(
        world.core.lock().grants,
        [(file.to_string(), "!bot:home".to_owned())]
    );
    assert_eq!(world.phone().transfers().active.len(), 1, "等主人处理");

    // 不自动再试，App 重启也一样。
    world.restart_phone().await;
    let after_restart = world
        .wait_transfer(|t| matches!(t.state, TransferState::LinkNotSent { .. }))
        .await;
    assert_eq!(world.core.lock().grants.len(), 1);

    // 原文件删了、核心的 tus 也不认这个编号了都不要紧：字节已经传完。
    std::fs::remove_file(&source).unwrap();
    world.core.lock().uploads.clear();
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::ResendFileLink {
                id: after_restart.id.clone(),
            },
        })
        .unwrap();
    world.wait_core(|core| core.grants.len() == 2).await;
    world
        .wait_transfer(|t| {
            t.id == after_restart.id && matches!(t.state, TransferState::LinkNotSent { .. })
        })
        .await;
    assert_eq!(world.core.lock().patches.len(), 1, "字节不重传");
}

#[tokio::test]
async fn a_failed_grant_also_keeps_the_upload() {
    let world = World::start().await;
    world.core.lock().grant_fails_with = Some(FileFailure::ServiceUnavailable);
    let source = world.write("a.mp4", &source_bytes(1024));
    world.phone().dispatch(room_upload(&source)).unwrap();
    let transfer = world
        .wait_transfer(|t| matches!(t.state, TransferState::LinkNotSent { .. }))
        .await;
    assert!(matches!(
        transfer.state,
        TransferState::LinkNotSent {
            reason: FileFailure::ServiceUnavailable,
            ..
        }
    ));
    // 这样清掉不碰服务器上的文件，也不碰手机上的原文件。
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::DismissTransfer {
                id: transfer.id,
                delete_local_file: false,
            },
        })
        .unwrap();
    assert!(source.exists());
    let core = world.core.lock();
    assert!(core.terminated.is_empty() && core.deleted.is_empty());
}

/// 字节传完后的“不发了”：文件留在服务器上，tus 也不发 DELETE。
#[tokio::test]
async fn stopping_after_the_bytes_are_up_leaves_the_file_on_the_server() {
    let world = World::start().await;
    let source = world.write("a.mp4", &source_bytes(1024));
    world.phone().dispatch(room_upload(&source)).unwrap();
    let transfer = world
        .wait_transfer(|t| matches!(t.state, TransferState::LinkNotSent { .. }))
        .await;
    world
        .phone()
        .dispatch(Action::Files {
            action: wonton_protocol::FileAction::CancelTransfer {
                id: transfer.id.clone(),
            },
        })
        .unwrap();
    assert!(world.phone().transfers().all().next().is_none());
    tokio::time::sleep(Duration::from_millis(200)).await;
    let core = world.core.lock();
    assert!(core.terminated.is_empty() && core.deleted.is_empty());
    assert_eq!(core.uploaded_bytes(), 1024);
}

#[tokio::test]
async fn the_original_of_an_upload_is_not_ours_to_delete() {
    let world = World::start().await;
    let source = world.write("a.mp4", b"abc");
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
    let done = world
        .wait_transfer(|t| t.state == TransferState::Done)
        .await;
    assert_eq!(
        world.phone().transfers().uploaded,
        std::slice::from_ref(&done)
    );
    assert!(matches!(
        world.phone().dispatch(Action::Files {
            action: FileAction::DismissTransfer {
                id: done.id,
                delete_local_file: true,
            }
        }),
        Err(CoreError::InvalidInput { .. })
    ));
    assert!(source.exists());
}
