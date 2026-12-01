//! 连接状态的判断规则（ADR-0032）：宽限、中继、恢复提示和诊断时限。
//!
//! 用例按被测行为分文件，共用的夹具在 [`common`]。

mod common;
mod diagnostic;
mod grace;
mod network;
mod recovery;
mod relay;
mod state;
