//! 加好友按邀请人的角色（ADR-0088 第 2、3 节）：出站的 Matrix 邀请在网关拦，`Allow` 照常、
//! `AskAdmin` 挂住等管理员答、`Deny` 403；分享给好友按对方角色的 `open_apps` 判定，越界 400，
//! 角色改了立刻按新范围。邀请走真的 Matrix 代理（假 Tuwunel），卡片用真的确认流程。
//!
//! 各行为分在同名子模块，共用的夹具在 `common`。

use super::TunnelPeer;
use super::tests;

#[path = "friend_gate_approval_tests.rs"]
mod approval_tests;
#[path = "friend_gate_bypass_tests.rs"]
mod bypass_tests;
#[path = "friend_gate_repair_tests.rs"]
mod friend_gate_repair_tests;
#[path = "friend_requests_tests.rs"]
mod friend_requests_tests;

#[path = "friend_gate_tests/asking.rs"]
mod asking;
#[path = "friend_gate_tests/common.rs"]
mod common;
#[path = "friend_gate_tests/denying.rs"]
mod denying;
#[path = "friend_gate_tests/sharing.rs"]
mod sharing;
