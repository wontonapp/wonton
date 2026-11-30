//! 核心在 MCP 总线上给 Agent 的收件箱工具（ADR-0119 第 3 节）：ask/present/recap/confirm/notify/wait/cancel/update。
//!
//! 工具只做参数校验和建条目；页面在发送时读进快照、按声明的域名生成 CSP。核心不认识具体 Agent。

mod ask;
mod cards;
mod common;
mod definitions;
mod dispatch;
mod manage;
mod present;

pub(crate) use definitions::definitions;
pub(crate) use dispatch::call;
