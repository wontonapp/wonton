//! 构造提供方、使用方和它们的 id 的共享夹具。

use super::*;

pub(in super::super) fn hello(version: &str, services: &str, manifest: &str) -> String {
    super::super::hello(version, services, manifest).replace("spec: \"0.2\"", "spec: '0.11'")
}

pub(in super::super) fn provider(version: &str, declares: bool) -> String {
    let declaration = if declares {
        "  provides:\n    x-acme.search: {service: web, port: 8080}\n"
    } else {
        ""
    };
    hello(version, "", &format!("  permissions: []\n{declaration}"))
}

pub(in super::super) fn consumer(declarations: &str) -> String {
    super::super::super::package(
        "  app:\n    image: consumer:1\n    environment:\n      URL: ${WONTON_X_ACME_SEARCH_URL}\n",
        &format!("  permissions: []\n{declarations}"),
    )
    .replace("spec: '0.5'", "spec: '0.11'")
    .replace("id: app.test", "id: app.consumer")
}

pub(in super::super) fn consumer_id() -> PluginId {
    PluginId::parse("app.consumer").unwrap()
}

/// 提供方带高权限的 `x-acme.agent`（高权限看提供方的权限）；`declares` 为假时这个版本还没有这项能力。
pub(in super::super) fn agent_provider(version: &str, declares: bool) -> String {
    provider(version, declares)
        .replace("x-acme.search:", "x-acme.agent:")
        .replace("  permissions: []", "  permissions: [docker.socket]")
        .replace(
            "    volumes: ['data:/data']",
            "    volumes: ['data:/data', '/var/run/docker.sock:/var/run/docker.sock']",
        )
}

pub(in super::super) fn wants_agent() -> String {
    consumer("  wants: [x-acme.agent]\n")
        .replace("WONTON_X_ACME_SEARCH_URL", "WONTON_X_ACME_AGENT_URL")
}
