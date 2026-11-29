//! 主人看到什么、能点什么（ADR-0020）：卡片上的按钮、链接没发出和重发、清理下载、播放失败的原因。只经由导出给原生壳的接口驱动。

use std::path::Path;
use std::time::Duration;

use crate::files_support::{Served, World, id, source_bytes};
use wonton_client::{
    Action, CoreError, FileCard, FileCardAction, FileCardActions, FileFailure, FileInfo,
    FileProblem, FileSource, TransferAction, TransferState, UploadSource,
};
use wonton_protocol::FileAction;

const MIB: usize = 1024 * 1024;

async fn info(world: &World, file: wonton_client::FileId) -> FileInfo {
    let card = world.phone().file_card(file).await;
    let FileCard::Ready { info } = card else {
        panic!("{card:?}");
    };
    info
}

async fn actions_of(world: &World, file: &wonton_client::FileId) -> FileCardActions {
    let info = info(world, file.clone()).await;
    world.phone().file_card_actions(info)
}

async fn download(world: &World, file: &wonton_client::FileId) -> wonton_client::Transfer {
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
        .wait_transfer(|t| t.file.as_ref() == Some(file) && t.state == TransferState::Done)
        .await
}

fn open_at(path: &Path) -> FileCardAction {
    FileCardAction::Open {
        path: path.to_str().unwrap().to_owned(),
    }
}

fn room_upload(source: &Path) -> Action {
    Action::Files {
        action: wonton_protocol::FileAction::UploadFile {
            source: UploadSource::Path {
                path: source.to_str().unwrap().to_owned(),
            },
            name: "a.mp4".to_owned(),
            mime_type: None,
            room: Some("!bot:home".to_owned()),
        },
    }
}

async fn playback_problem(world: &World, file: wonton_client::FileId) -> FileProblem {
    world.phone().file_playback_problem(file).await
}

#[path = "files_cards/card.rs"]
mod card;
#[path = "files_cards/cleanup.rs"]
mod cleanup;
#[path = "files_cards/listing.rs"]
mod listing;
#[path = "files_cards/playback.rs"]
mod playback;
#[path = "files_cards/retry.rs"]
mod retry;
#[path = "files_cards/source.rs"]
mod source;
#[path = "files_cards/upload.rs"]
mod upload;
