//! 一键安装、一键升级（ADR-0017 的“一键更新”）：核心取预览、自己判断要不要请主人拿主意，不用拿主意的直接开始。

use axum::http::Method;
use wonton_client::{
    Action, CapabilityProviderRef, InstallPreview, InstallProgress, InstallStage, InstalledPlugin,
    PluginFailure, PluginState, PluginTaskState, PluginsViewModel, StoreConfirmation,
    StoreUpdateState, UpgradeOffer,
};

use super::rig::{Canned, Rig, core_error, installed, listing, preview, running};

mod common;
use common::*;

#[path = "now/confirmation.rs"]
mod confirmation;
#[path = "now/failure.rs"]
mod failure;
#[path = "now/install.rs"]
mod install;
#[path = "now/updatable.rs"]
mod updatable;
#[path = "now/upgrade.rs"]
mod upgrade;
#[path = "now/upgrade_all.rs"]
mod upgrade_all;
