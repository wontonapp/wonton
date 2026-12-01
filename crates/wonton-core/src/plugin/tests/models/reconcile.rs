//! 对账：网关丢状态或凭据命令结局未知后，巡检按记下的变量补发并恢复，不重建容器、不换凭据。
//!
//! 用例按被测行为分在 `reconcile/` 子模块，夹具都在 [`common`]。

use super::*;

mod common;
mod failure;
mod lost;
mod partial;
mod rebuild;
mod unknown;

// 测试函数由测试框架按定义注册，编译器看不到这些重导出的使用；留着保住旧路径 tests::models::<测试名>。
#[allow(unused_imports)]
pub(super) use common::*;
#[allow(unused_imports)]
pub(super) use failure::*;
#[allow(unused_imports)]
pub(super) use lost::*;
#[allow(unused_imports)]
pub(super) use partial::*;
#[allow(unused_imports)]
pub(super) use rebuild::*;
#[allow(unused_imports)]
pub(super) use unknown::*;
