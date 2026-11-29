//! 身份校验的行为测试：名字和地址校验、令牌、委派、SRV、重定向、超时、Wonton 发现、配对路由。
//!
//! 各行为分在同名子模块，共用的假 DNS、HTTP 交换和时钟在 `common`。

use std::{
    collections::VecDeque,
    net::IpAddr,
    sync::{
        Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
};

use reqwest::StatusCode;
use wonton_protocol::SecretString;

use super::https::{HttpResponse, append_bounded, discovery_get, public_addresses};
use super::*;

use common::*;

#[path = "tests/addresses.rs"]
mod addresses;
#[path = "tests/common.rs"]
mod common;
#[path = "tests/delegation.rs"]
mod delegation;
#[path = "tests/discovery.rs"]
mod discovery;
#[path = "tests/limits.rs"]
mod limits;
#[path = "tests/literal.rs"]
mod literal;
#[path = "tests/name.rs"]
mod name;
#[path = "tests/paired.rs"]
mod paired;
#[path = "tests/redirects.rs"]
mod redirects;
#[path = "tests/srv.rs"]
mod srv;
#[path = "tests/timeout.rs"]
mod timeout;
#[path = "tests/token.rs"]
mod token;
#[path = "tests/userinfo.rs"]
mod userinfo;
