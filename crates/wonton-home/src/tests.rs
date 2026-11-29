//! 登记、准入和运维配置的行为测试；各行为分在同名子模块，共用的 ACME、DNS 上游和整套服务夹具在 `common`，
//! 指标和系统身份另在 `tests_metrics`、`tests_system`。

use crate::{
    admin::{self, Command},
    auth::canonical,
    config::{Config, Relay, System},
    service::App,
    store::{Store, hex, now, random_token},
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use iroh::SecretKey;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
use tokio::sync::Mutex;

use common::*;

#[path = "tests/caa.rs"]
mod caa;
#[path = "tests/common.rs"]
mod common;
#[path = "tests/config.rs"]
mod config;
#[path = "tests/metrics.rs"]
mod metrics;
#[path = "tests/proxies.rs"]
mod proxies;
#[path = "tests/registration.rs"]
mod registration;
#[path = "tests/signature.rs"]
mod signature;
#[path = "tests/store.rs"]
mod store;
#[path = "tests/suspension.rs"]
mod suspension;

#[path = "tests_metrics.rs"]
mod metric_tests;

#[path = "tests_system.rs"]
mod system_tests;
