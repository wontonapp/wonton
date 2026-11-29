use std::net::SocketAddr;
use std::path::PathBuf;

use crate::owner;
use crate::plugin::names::Instance;
use crate::plugin::network_pool::{self, NetworkPool};

use super::defaults::{DEFAULT_INSTALL_TIMEOUT, DEFAULT_RELAY_DIR, docs_dir, host_dev, host_udev};
use super::hosts::PublicUrls;
use super::parse::{
    LanOverrides, doh_url, lan_addresses, optional_authority, parse, people_limits, proxy_address,
    secs, send_limits, store_config, vapid_settings,
};
use super::relays::{builtin_relays, parse_relays, relay_list_var, relay_settings_file};
use super::types::{Config, ConfigError, OidcProviderConfig, invalid};
use super::validate::{base_domain, check_owner_settings, matrix_config, provider_url};

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
    }

    /// 启动配置：每项一行，和环境变量一一对应。
    #[allow(clippy::too_many_lines, reason = "每项一行，拆开会更难对照环境变量")]
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let data_dir =
            PathBuf::from(get("WONTON_DATA_DIR").ok_or(ConfigError::Missing("WONTON_DATA_DIR"))?);
        if !data_dir.is_absolute() {
            return Err(invalid("WONTON_DATA_DIR", "必须是绝对路径"));
        }
        let relay_dir =
            PathBuf::from(get("WONTON_RELAY_DIR").unwrap_or_else(|| DEFAULT_RELAY_DIR.into()));
        if !relay_dir.is_absolute() {
            return Err(invalid("WONTON_RELAY_DIR", "必须是绝对路径"));
        }
        let base_domain =
            base_domain(get("WONTON_BASE_DOMAIN").unwrap_or_else(|| "wonton.localhost".into()))?;
        let port = parse(&get, "WONTON_PUBLIC_PORT", 8080u16)?;
        let listen = parse(
            &get,
            "WONTON_LISTEN",
            SocketAddr::from(([0, 0, 0, 0], port)),
        )?;
        let oidc = match (get("WONTON_OIDC_ADMIN_URL"), get("WONTON_OIDC_PUBLIC_URL")) {
            (Some(admin_url), Some(public_url)) => Some(OidcProviderConfig {
                admin_url: provider_url("WONTON_OIDC_ADMIN_URL", &admin_url)?,
                public_url: provider_url("WONTON_OIDC_PUBLIC_URL", &public_url)?,
            }),
            (None, None) => None,
            _ => {
                return Err(invalid(
                    "WONTON_OIDC_ADMIN_URL",
                    "WONTON_OIDC_ADMIN_URL 与 WONTON_OIDC_PUBLIC_URL 必须同时设置",
                ));
            }
        };
        let matrix = matrix_config(&get, &base_domain)?;
        let relay_settings_file = relay_settings_file(&get, &data_dir);
        check_owner_settings(&get)?;
        let owner_name = get("WONTON_OWNER_NAME");
        let username = owner_name
            .clone()
            .unwrap_or_else(|| owner::DEFAULT_USERNAME.into());
        let core_container = get("WONTON_CORE_CONTAINER");
        let host_dev = host_dev(get("WONTON_HOST_DEV"), core_container.is_none())?;
        let host_udev = host_udev(get("WONTON_HOST_UDEV"), core_container.is_none())?;
        let (push_vapid_key, push_vapid_subject) = vapid_settings(&get)?;
        let LanOverrides {
            fixed: lan_addresses,
            announce: announce_addresses,
        } = lan_addresses(&get)?;
        Ok(Self {
            data_dir,
            relay_dir,
            listen,
            public: PublicUrls {
                scheme: "http".into(),
                base_domain,
                port,
            },
            core_container,
            host_dev,
            host_udev,
            lan_addresses,
            announce_addresses,
            client_port: parse(
                &get,
                "WONTON_CLIENT_PORT",
                std::num::NonZeroU16::new(crate::entry_containers::DEFAULT_CLIENT_PORT)
                    .expect("默认端口不是 0"),
            )?,
            egress_proxy: proxy_address(&get, "WONTON_EGRESS_PROXY")?,
            egress_proxy_detected: proxy_address(&get, "WONTON_EGRESS_PROXY_DETECTED")?,
            doh_url: doh_url(&get)?,
            plugin_slice: get("WONTON_PLUGIN_SLICE").filter(|value| !value.is_empty()),
            plugin_network_pool: parse(&get, network_pool::VAR, NetworkPool::default())?,
            instance: Instance::parse(get("WONTON_INSTANCE").as_deref())
                .map_err(|e| invalid("WONTON_INSTANCE", &e))?,
            system_plugins: get("WONTON_SYSTEM_PLUGINS").map(PathBuf::from),
            default_plugins: get("WONTON_DEFAULT_PLUGINS").map(PathBuf::from),
            docs: docs_dir(get("WONTON_DOCS")),
            store: store_config(&get)?,
            confirmation_ttl: secs(&get, "WONTON_CONFIRMATION_TTL_SECS", 600)?,
            confirmation_window: secs(&get, "WONTON_CONFIRMATION_WINDOW_SECS", 1800)?,
            send_limits: send_limits(&get)?,
            people_limits: people_limits(&get)?,
            oidc,
            matrix,
            tusd: optional_authority(&get, "WONTON_TUSD_URL")?,
            mailpit: optional_authority(&get, "WONTON_MAILPIT_URL")?,
            tz: get("TZ").unwrap_or_else(|| "UTC".into()),
            puid: parse(&get, "WONTON_PUID", 1000)?,
            pgid: parse(&get, "WONTON_PGID", 1000)?,
            username,
            owner_name,
            install_timeout: secs(
                &get,
                "WONTON_INSTALL_TIMEOUT_SECS",
                DEFAULT_INSTALL_TIMEOUT.as_secs(),
            )?,
            tunnel_port: parse(&get, "WONTON_TUNNEL_PORT", 0)?,
            relays: parse_relays(&get)?,
            builtin_relays: builtin_relays(&get)?,
            relay_list_url: relay_list_var(&get, "WONTON_RELAY_LIST_URL"),
            relay_list_pubkey: relay_list_var(&get, "WONTON_RELAY_LIST_PUBKEY"),
            relay_settings_file,
            push_listen: get("WONTON_PUSH_LISTEN").filter(|value| !value.is_empty()),
            push_vapid_key,
            push_vapid_subject,
            matrix_rtc_listen: get("WONTON_MATRIX_RTC_LISTEN").filter(|value| !value.is_empty()),
            federation_listen: get("WONTON_FEDERATION_LISTEN")
                .unwrap_or_else(|| "0.0.0.0:8448".into()),
            matrix_federation_addr: get("WONTON_MATRIX_FEDERATION_ADDR")
                .unwrap_or_else(|| "tuwunel.wonton.internal:8448".into()),
            peer_tls_dir: get("WONTON_PEER_TLS_DIR")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
            core_source: get("WONTON_CORE_SOURCE"),
            install_dir: get("WONTON_INSTALL_DIR").map(PathBuf::from),
        })
    }

    /// 按数据目录里的记录定下主人的用户名，第一次启动时记下来（ADR-0022）。对不上就启动失败。
    pub fn lock_owner(mut self) -> Result<Self, owner::LockError> {
        self.username = owner::lock_username(&self.core_state_dir(), self.owner_name.as_deref())?;
        Ok(self)
    }

    pub fn core_state_dir(&self) -> PathBuf {
        self.data_dir.join("core")
    }

    pub fn apps_dir(&self) -> PathBuf {
        self.data_dir.join("apps")
    }

    pub fn shares_dir(&self) -> PathBuf {
        self.data_dir.join("shares")
    }
}
