//! 客户端入口的凭据：清单里的 `credentials`、发过的密码和网关代加的认证头。

use super::super::entry::PluginStatus;
use super::super::manifest::PluginId;

use super::PluginManager;
use crate::clients::passwords::State;

impl PluginManager {
    /// 清单声明的 `credentials`（插件没装、不是这个模式时为空）。
    pub(crate) fn credentials_auth(
        &self,
        id: &PluginId,
    ) -> Option<wonton_protocol::manifest::CredentialsAuth> {
        let plugins = self.plugins.read().expect("插件表锁中毒");
        let http = plugins
            .get(id)?
            .listed
            .as_ref()?
            .manifest
            .clients
            .as_ref()?
            .http
            .as_ref()?;
        http.auth.credentials.clone()
    }

    /// 有没完成的凭据操作的运行中插件：后台重试的对象。
    pub(crate) fn plugins_with_pending_credentials(&self) -> Vec<PluginId> {
        let Some(store) = &self.client_passwords else {
            return Vec::new();
        };
        let plugins = self.plugins.read().expect("插件表锁中毒");
        plugins
            .iter()
            .filter(|(_, entry)| {
                matches!(
                    entry.status,
                    PluginStatus::Running | PluginStatus::Degraded { .. }
                )
            })
            .filter(|(id, _)| {
                store
                    .snapshots(id.as_str())
                    .iter()
                    .any(|snapshot| snapshot.state != State::Ready)
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// 现在能不能跑凭据命令：插件在运行、`clients.http` 的服务在跑，而且确实用 `credentials`。
    pub(crate) fn credential_target(
        &self,
        id: &PluginId,
    ) -> Option<crate::clients::credentials::CredentialTarget> {
        let plugins = self.plugins.read().expect("插件表锁中毒");
        let entry = plugins.get(id)?;
        if !matches!(
            entry.status,
            PluginStatus::Running | PluginStatus::Degraded { .. }
        ) {
            return None;
        }
        let http = entry
            .listed
            .as_ref()?
            .manifest
            .clients
            .as_ref()?
            .http
            .as_ref()?;
        if !entry.serving.contains(&http.service) {
            return None;
        }
        let credentials = http.auth.credentials.clone()?;
        let service = credentials.service.as_deref().unwrap_or(&http.service);
        if !entry.serving.contains(service) {
            return None;
        }
        Some(crate::clients::credentials::CredentialTarget {
            container: self.cfg.instance.container(&id.slug(), service),
            credentials,
        })
    }

    /// `credentials` 的入口能不能开：成功发过一次密码才真；不用这个模式的插件不受限。
    pub(crate) fn credentials_ready(&self, id: &PluginId) -> bool {
        if self.credentials_auth(id).is_none() {
            return true;
        }
        self.client_passwords
            .as_ref()
            .is_some_and(|store| store.issued(id.as_str()))
    }

    pub fn gateway_auth_headers(
        &self,
        id: &PluginId,
        plugin_admin: bool,
    ) -> Result<Vec<(hyper::header::HeaderName, hyper::header::HeaderValue)>, String> {
        let plugins = self.plugins.read().expect("插件表锁中毒");
        let entry = plugins.get(id).ok_or_else(|| "插件未安装".to_owned())?;
        let listed = entry
            .listed
            .as_ref()
            .ok_or_else(|| "插件清单不可用".to_owned())?;
        let gateway = listed
            .manifest
            .clients
            .as_ref()
            .and_then(|clients| clients.http.as_ref())
            .and_then(|http| http.auth.gateway.as_ref())
            .ok_or_else(|| "插件不是 gateway 密码入口".to_owned())?;
        let secrets = self
            .store
            .secrets()
            .load(id)
            .map_err(|error| error.to_string())?
            .unwrap_or_default();
        let generated = super::super::secrets::generated_values(
            &listed.manifest,
            &secrets,
            &self.owner_languages(),
        )
        .map_err(|error| error.to_string())?;
        let owner = self.cfg.profile.owner();
        let rendered = super::super::proxy_auth::render_gateway_headers(
            &gateway.headers,
            &owner,
            plugin_admin,
            &generated,
            &self.owner_languages(),
        )
        .map_err(|error| error.to_string())?;
        rendered
            .into_iter()
            .map(|(name, value)| {
                let value = hyper::header::HeaderValue::from_str(&value)
                    .map_err(|error| error.to_string())?;
                Ok((name, value))
            })
            .collect()
    }

    /// 第三方客户端入口验证 Basic 用的用户名（ADR-0021「接口」）：这批密码都挂在主人名下。
    pub(crate) fn owner_username(&self) -> String {
        self.cfg.profile.owner().username
    }
}
