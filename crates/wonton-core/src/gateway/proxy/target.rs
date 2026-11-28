use std::net::SocketAddr;

use crate::plugin::upstreams::Endpoint;

/// 转发目标：内网地址或 unix 套接字，以及出错时给用户看的名称。
pub struct Target<'a> {
    pub endpoint: &'a Endpoint,
    pub name: &'a str,
}

pub struct Forwarded<'a> {
    pub client: Option<SocketAddr>,
    pub scheme: &'a str,
    /// 插件网页的打开者（ADR-0045 第 6 节），`Build` 时覆盖客户端带的同名头。
    pub web_user: Option<&'a str>,
    /// `clients.http.single_host` 的规范对外地址：`Host` 和 `X-Forwarded-Proto` 按它改写，
    /// 原 `Host` 进 `X-Forwarded-Host`（ADR-0089 第 5 节）。
    pub external_url: Option<&'a str>,
}
