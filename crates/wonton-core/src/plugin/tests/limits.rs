//! 插件上限（ADR-0037）：默认值和 compose 覆盖、主人修改与恢复、非法取值、OOM 通知和降级。
//! 用例按被测行为分在子模块里，夹具都在 [`common`]。

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::super::PluginManager;
use super::super::fake_docker::FakeDocker;
use super::super::gpu::fake_host::FakeHost;
use super::super::languages::Languages;
use super::super::manifest::{Permission, PluginId};
use super::super::names::container_name;
use super::super::store::{InstalledRecord, Store};
use super::super::{PluginStatus, PluginView};
use super::manager::manager_with;
use super::{langs, message, package};

#[path = "limits/common.rs"]
mod common;
pub(super) use common::{
    GIB, host_config, limits, manager_on, memory_only, only, plugin, record_of, wait_for_notice,
};

#[path = "limits/bot_limits.rs"]
mod bot_limits;
#[path = "limits/defaults.rs"]
mod defaults;
#[path = "limits/failures.rs"]
mod failures;
#[path = "limits/oom_degraded.rs"]
mod oom_degraded;
#[path = "limits/oom_notices.rs"]
mod oom_notices;
#[path = "limits/persistence.rs"]
mod persistence;
#[path = "limits/refusals.rs"]
mod refusals;
#[path = "limits/updates.rs"]
mod updates;
#[path = "limits/validation.rs"]
mod validation;
