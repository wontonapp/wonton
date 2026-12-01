mod actions;
mod capability;
mod common;
mod compat;
mod forms;
mod hint;
mod install_decisions;
mod legacy_fields;
mod permission;
mod problem;
mod remote_mcp;
mod settings;
mod store;
mod task;

use serde_json::json;

use super::*;
use crate::Action;
use common::*;
