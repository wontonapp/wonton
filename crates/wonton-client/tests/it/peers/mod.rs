//! “其他服务器”页面（ADR-0050）的行为测试：新的动作各打各的接口，设置首页的“其他服务器”一行跟着列表出现；
//! 对面是本机假扮的核心管理接口。
//!
//! 各行为分在子模块，共用夹具在 `common`。

use std::time::{Duration, Instant};

use axum::http::{Method, StatusCode};
use wonton_client::{
    Action, PeerCode, PeerError, PeerRequestRow, PeerRow, PeerStatus, PeersState, PeersViewModel,
    RejectedPeerRow, SecretString, SettingsEntry,
};
use wonton_protocol::{
    PEER_ERROR_HEADER, PEERS_PATH, PeerScan, PeersView, peer_code_path, peer_code_reset_path,
    peer_path, peer_rejected_path, peer_request_approve_path, peer_request_reject_path,
};

use crate::plugins::rig::{Canned, Headered, Rig, WAIT};

mod code;
mod common;
use common::*;
mod failures;
mod listing;
mod polling;
mod removal;
mod requests;
mod scanning;
mod status;
