//! 夹具：按份生成联邦配置、起一组测试 Tuwunel、注册用户、邀请和加入。

mod client;
mod cluster;
mod config;
mod invites;

pub(crate) use client::{Account, create_room, invite, join, register_user, wait_ready};
pub(crate) use cluster::{Cluster, ClusterServer};
pub(crate) use config::{cluster_config, image};
pub(crate) use invites::{expect_invite_accepted, expect_invite_rejected, register_user_on};
