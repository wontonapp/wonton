//! 会话服务的测试：按行为分在同名子模块，共用的时钟、现场和请求夹具留在 `common`。

use std::cell::Cell;
use std::sync::{Arc, Barrier};
use std::thread;

use tempfile::TempDir;
use wonton_protocol::media::{
    ControlOp, DeviceProfile, IllegalTransition, MediaItemRef, MediaKind, MediaTrack, PlaybackPlan,
    PlaybackRequest, PlaybackSession, ProviderStream, Queue, QueueMode, StopReason, TrackKind,
};

use super::*;
use crate::media::store::{MediaStoreError, Store, StoredSession};

mod common;
mod control;
mod error;
mod position;
mod queue;
mod start;
mod stop;
mod takeover;

use common::*;
