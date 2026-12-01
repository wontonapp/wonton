//! 总线连插件的连接：超限和失败按请求归属，插件的错误不拆共享的连接，只丢出错的那条连接，卡死的会话会被换掉。
//! 假插件在 [`super::upstream_support`]。
//!
//! 用例按被测行为分在同名子模块，夹具都在 [`common`]。

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::test_support::{Notes, serve_notes};
use super::upstream::{CallError, ReadError, UncertainKind, Upstreams};
use super::upstream_support::*;
use crate::plugin::{McpServer, PluginId, ToolLimits};

#[path = "upstream_tests/common.rs"]
mod common;
#[path = "upstream_tests/connect.rs"]
mod connect;
#[path = "upstream_tests/oversized.rs"]
mod oversized;
#[path = "upstream_tests/session.rs"]
mod session;
#[path = "upstream_tests/shared_connection.rs"]
mod shared_connection;
#[path = "upstream_tests/timeouts.rs"]
mod timeouts;
#[path = "upstream_tests/tool_lists.rs"]
mod tool_lists;

pub(in crate::mcp) use common::*;
