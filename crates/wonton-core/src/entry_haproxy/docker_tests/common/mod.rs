//! 共用夹具：网络和地址、容器和整条链的启动、渲染出的配置和证书，以及请求、等待和断言来源。

use crate::test_docker::Names;

mod chain;
mod config;
mod docker;
mod network;
mod spawn;

pub(crate) use config::{BACKEND_CONFIG, check_model, connector_config, write_files};
pub(crate) use docker::{CURL, connected_engine, docker, must_docker, real_is, wait_loaded};
pub(crate) use network::{Setup, network_args, owned, setup_network, subnets};
pub(crate) use spawn::spawn_chain;

pub(crate) const SUFFIX: &str = "home.example.test";

/// 请求从哪个来源发：两个客户端容器各自有 IPv4 和 IPv6 地址。
#[derive(Clone, Copy)]
pub(super) enum From {
    A,
    B,
}

pub(super) struct Chain {
    /// 清理由它负责（Drop 里按实例名收容器和网络）。
    _names: Names,
    /// 挂给容器的证书目录：删了容器里的 crt-list 还在，客户端也没了根证书。
    _dir: tempfile::TempDir,
    pub(crate) entry4: String,
    pub(crate) connector4: String,
    pub(crate) connector4b: String,
    pub(crate) connector6: String,
    pub(crate) connector6b: String,
    pub(crate) client_a: String,
    pub(crate) client_b: String,
    pub(crate) client4a: String,
}
