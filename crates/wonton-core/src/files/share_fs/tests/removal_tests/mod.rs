//! 回收槽和私有名字上的东西。

mod common;
use common::*;
mod cross_branch;
mod delete;
mod prepare;
mod quota;
mod recover;
mod trash_check;
mod upload_temp;
mod visibility;

use super::*;
use crate::files::test_support::any_langs;
