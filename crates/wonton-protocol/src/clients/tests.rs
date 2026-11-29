//! 客户端接口类型的往返和向后兼容：核心比 App 新时，枚举落到 `Other`，旧的请求体照旧解析。

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use super::*;
use crate::{
    Action, ClientsAction, ClientsBlocked, ClientsGuests, ClientsProblem, ClientsSettingsViewModel,
    ClientsState, ClientsViewModel, SecretString,
};

mod common;
use common::*;

#[path = "tests/actions.rs"]
mod actions;
#[path = "tests/failures.rs"]
mod failures;
#[path = "tests/ingress.rs"]
mod ingress;
#[path = "tests/paths.rs"]
mod paths;
#[path = "tests/requests.rs"]
mod requests;
#[path = "tests/responses.rs"]
mod responses;
#[path = "tests/unknown.rs"]
mod unknown;
#[path = "tests/views.rs"]
mod views;
