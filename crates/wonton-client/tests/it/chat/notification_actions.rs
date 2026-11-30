//! 通知动作、未读和锁屏隐私的核心行为回归。
//!
//! 各行为分在子模块，共用夹具在 `common`。

use serde_json::json;
use wonton_client::{Action, CoreError, SettingsEntry};
use wonton_matrix::MessageBody;
use wonton_protocol::{ComposerViewModel, ImageUpload, SendState, TimelineAction, TimelineTarget};

use super::push::wait_connected;
use super::support::{Home, Phone, WAIT};
use super::{accept_the_bots_invite, bot_receives};

mod answers;
mod cold_start;
mod common;
mod forms;
mod lock_screen;
mod reply;
pub(super) use common::*;
