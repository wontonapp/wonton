//! 核心和 Tuwunel 的行为：管理账号的注册、复用、失效后重新登录和管理员权限；代 Bot 建号、建主房间和清理。
//! 都在假 Tuwunel（[`super::fake`]）上验证。

mod admin;
mod common;
mod failures;
mod names;
mod provision;
mod reinstall;
mod rooms;

pub(super) use super::fake;
