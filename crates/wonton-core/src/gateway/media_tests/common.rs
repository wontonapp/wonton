//! 各行为子模块共用的假提供方和网关夹具。

use super::*;

#[path = "common/fixture.rs"]
mod fixture;
#[path = "common/provider.rs"]
mod provider;

pub(in crate::gateway) use fixture::*;
pub(in crate::gateway) use provider::*;
