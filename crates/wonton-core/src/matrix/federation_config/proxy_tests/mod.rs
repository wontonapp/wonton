//! 真实 Tuwunel（v1.9.4）经核心的联邦转发组件互通（ADR-0050）：两套同时起。Tuwunel 的配置就是
//! `wonton-core init` 写的那份，只把代理地址换成测试进程里的转发组件（Linux 上还换了监听地址，见
//! [`common::HOST_NETWORK`]）；两台的 `/etc/hosts` 和 DNS 里都没有对方的名字，联邦只能经 CONNECT 代理和 iroh 走。

mod common;
mod federate;

pub(super) use common::{Core, Pairings, Stack, diagnose, received, send_text, until};
