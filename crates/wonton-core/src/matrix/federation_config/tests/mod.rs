//! 真实 Tuwunel 的联邦名单热加载：第二份配置文件的原地重写、核心经管理房间命令重读。

mod admin_room;
mod common;
mod second_file;

pub(super) use common::{
    Account, Cluster, ClusterServer, cluster_config, create_room, expect_invite_accepted,
    expect_invite_rejected, image, invite, join, register_user, register_user_on, wait_ready,
};
