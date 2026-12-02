//! 各行为子模块共用：起 tusd 的现场、手机端的请求帮手和 tusd 回话的读法。

use super::*;

#[path = "common/answer.rs"]
mod answer;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/tusd.rs"]
mod tusd;

pub(in crate::gateway) use answer::Answer;
pub(in crate::gateway) use setup::{connect_phone, setup};
pub(in crate::gateway) use tusd::{Tusd, free_port, start_tusd};
