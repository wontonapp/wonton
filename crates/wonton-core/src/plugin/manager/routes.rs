//! 网关查询的插件路由：插件表现在是什么样，网关看到的就是什么。

use std::sync::Arc;

use super::super::capabilities::WEB_STORAGE;
use super::super::entry::Entry;
use super::super::entry::PluginStatus;
use super::super::install_hosted::{effective_status, hosted_capability, provider_in};
use super::super::install_storage::storage_need;
use super::super::manifest::{Manifest, PluginId, Sso};
use super::super::manifest_clients::ClientsHttp;
use super::super::manifest_static::content_security_policy;
use super::super::proxy_auth::ProxyAuth;
use super::super::upstreams::Endpoint;

use super::PluginManager;

/// 客户端入口（ADR-0021）网关转发要的东西：清单的 `clients.http` 原文和解析出的转发地址。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientsRoute {
    /// 清单的 `clients.http`：开关之外的检查（路径规则、auth、auth_failures）都按它来。
    pub http: ClientsHttp,
    /// 核心访问 `clients.http.service` 的地址；服务容器不在（插件没运行）时为空。
    pub upstream: Option<Endpoint>,
}

/// 网关查询用的路由信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub id: PluginId,
    pub status: PluginStatus,
    /// 核心可直接访问的插件网页地址。
    pub upstream: Option<Endpoint>,
    /// 清单 `webui` 指向的服务现在能用：插件整体异常时网关也照常转发。
    pub web_serving: bool,
    /// 网页响应是否要加跨源隔离策略头。
    pub cross_origin_isolated: bool,
    /// `sso: proxy` 时网关代加的凭据。
    pub proxy: Option<Arc<ProxyAuth>>,
    /// 请求路径是否精确匹配本次路由清单登记的 OIDC 登录回调。
    pub oidc_callback: bool,
    /// 托管插件（ADR-0080）：`upstream` 是提供方，网关还要带上插件 ID、加按清单算的响应头。
    pub hosted: Option<HostedRoute>,
    /// 声明了 `clients.http` 时的客户端入口（ADR-0021）；没声明时为空。
    pub clients: Option<ClientsRoute>,
    /// `webui.guests: true`：能建访客链接，入口上认访客 Cookie（ADR-0090 第 5 节）。
    pub guests: bool,
}

/// 网关转发托管插件的请求要的东西。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostedRoute {
    /// 网关下发的 `Content-Security-Policy`（ADR-0080 第 4 节），盖掉提供方给的。
    pub csp: String,
    /// 提供方回 404 时改取的文件（相对站点根，不带开头的 `/`）。
    pub fallback: Option<String>,
    /// 清单写了 `web_storage`（ADR-0080 第 6 节）时 `/_wonton/data/` 转去哪；没写时为空，网关回 404。
    pub storage: Option<StorageRoute>,
}

/// 数据存储的转发目标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageRoute {
    /// 提供方运行中时的地址；没装或没在运行时为空，网关回“没有就绪”。
    pub upstream: Option<Endpoint>,
}

/// 请求路径是否精确匹配本次路由清单登记的 OIDC 登录回调。
fn oidc_callback(entry: &Entry, path: &str) -> bool {
    entry
        .listed
        .as_ref()
        .and_then(|listed| listed.manifest.webui.as_ref())
        .filter(|webui| webui.sso == Sso::Oidc)
        .and_then(|webui| webui.oidc.as_ref())
        .is_some_and(|client| client.redirect_paths.iter().any(|p| p == path))
}

/// 清单声明了 `clients.http` 就给路由；转发地址用部署时解析的那个，清单变了就当没解析出来，
/// 等重新部署（ADR-0021 的开关关着不在这里看：开关在插件记录里，入口侧自己查）。
fn clients_route(manifest: Option<&Manifest>, entry: &Entry) -> Option<ClientsRoute> {
    let http = manifest?.clients.as_ref()?.http.clone()?;
    Some(ClientsRoute {
        upstream: entry
            .clients
            .as_ref()
            .filter(|resolved| resolved.http == http)
            .filter(|_| {
                matches!(
                    entry.status,
                    PluginStatus::Running | PluginStatus::Degraded { .. }
                ) && entry.serving.contains(&http.service)
            })
            .and_then(|resolved| resolved.upstream.clone()),
        http,
    })
}

/// 清单能接待匿名访客（`webui.guests`）。
fn guests_declared(manifest: Option<&Manifest>) -> bool {
    manifest
        .and_then(|manifest| manifest.webui.as_ref())
        .is_some_and(|webui| webui.guests)
}

impl PluginManager {
    pub fn route(&self, slug: &str, path: &str) -> Option<Route> {
        let langs = self.owner_languages();
        let plugins = self.plugins.read().expect("插件表锁中毒");
        let (id, entry) = plugins.iter().find(|(id, _)| id.slug() == slug)?;
        let manifest = entry.listed.as_ref().map(|listed| &listed.manifest);
        if let Some(capability) = manifest.and_then(hosted_capability) {
            let spec = manifest
                .and_then(|m| m.static_web.clone())
                .unwrap_or_default();
            return Some(Route {
                id: id.clone(),
                status: effective_status(&plugins, entry, &langs),
                upstream: provider_in(&plugins, capability, &langs).and_then(|p| p.endpoint),
                web_serving: false,
                cross_origin_isolated: manifest
                    .and_then(|m| m.webui.as_ref())
                    .is_some_and(|webui| webui.cross_origin_isolated),
                proxy: entry.proxy.clone(),
                oidc_callback: oidc_callback(entry, path),
                hosted: Some(HostedRoute {
                    csp: content_security_policy(&spec),
                    fallback: spec.fallback,
                    storage: manifest.and_then(storage_need).map(|_| StorageRoute {
                        upstream: provider_in(&plugins, WEB_STORAGE.name, &langs)
                            .and_then(|p| p.endpoint),
                    }),
                }),
                clients: clients_route(manifest, entry),
                guests: guests_declared(manifest),
            });
        }
        Some(Route {
            id: id.clone(),
            status: entry.status.clone(),
            upstream: entry.upstream.clone(),
            web_serving: entry
                .listed
                .as_ref()
                .and_then(|listed| listed.manifest.webui.as_ref())
                .is_some_and(|webui| entry.serving.contains(&webui.service)),
            cross_origin_isolated: entry
                .listed
                .as_ref()
                .and_then(|listed| listed.manifest.webui.as_ref())
                .is_some_and(|webui| webui.cross_origin_isolated),
            proxy: entry.proxy.clone(),
            oidc_callback: oidc_callback(entry, path),
            hosted: None,
            clients: clients_route(manifest, entry),
            guests: guests_declared(manifest),
        })
    }
}
