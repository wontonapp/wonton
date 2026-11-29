//! 升级时对依赖能力的处理：缺提供方和换装的拦截、高权限替换、预览里勾选想连的应用、失败回滚。

use std::collections::BTreeMap;
use std::sync::Mutex;

use wonton_protocol::BlockedCategory;

use super::*;
use crate::plugin::dependencies::CapabilityAccessError;

mod common;
pub(super) use common::hello;
pub(super) use common::*;

#[path = "capability_deps/preview.rs"]
mod preview;
#[path = "capability_deps/privilege.rs"]
mod privilege;
#[path = "capability_deps/provider_upgrade.rs"]
mod provider_upgrade;
#[path = "capability_deps/rollback.rs"]
mod rollback;
#[path = "capability_deps/selection.rs"]
mod selection;
