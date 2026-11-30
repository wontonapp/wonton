//! 出口代理插件的行为：选中与切换、中转位置、没就绪和失败时挡消费者、单例、`NO_PROXY` 合并。
//!
//! 各行为分在同名子模块，共用的清单、安装和探测夹具放在 `common`。

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};

use ipnet::Ipv4Net;

use serde_json::json;
use wonton_protocol::{EgressFailure, EgressProxySource, EgressProxyUpdate};

use super::super::egress::probe::{Prober, Scripted};
use super::super::egress::settings::Egress;
use super::super::fake_docker::FakeDocker;
use super::super::lan::{Lan, detect::Detector};
use super::super::languages::Languages;
use super::super::{PluginId, PluginManager, PluginPackage, PluginStatus};
use super::lan::{Host, add_default_bridge, office};
use super::manager::{manager_in_container, manager_in_instance, manager_with};
use super::{env_of_container, langs, package};

mod blocking;
mod common;
mod failure;
mod no_proxy;
mod relay;
mod selection;
mod singleton;

pub(super) use common::{
    assert_consumer_blocked, consumer, install, lan, proxy_app, starts, update,
};
