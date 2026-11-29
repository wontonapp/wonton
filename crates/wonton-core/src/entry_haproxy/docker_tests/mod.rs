//! 真 HAProxy（[`HAPROXY_IMAGE`](crate::entry_compose::HAPROXY_IMAGE)）跑渲染结果：先用 `-c` 校验三种模型，
//! 再起一个入口、两个连接器和一个假后端，验证对上一条条的实测行为。

mod auth_failures;
mod common;
mod config_check;
mod frontend;
mod header_trust;

pub(super) use common::{
    BACKEND_CONFIG, CURL, SUFFIX, connected_engine, docker, must_docker, real_is, subnets,
    wait_loaded,
};
