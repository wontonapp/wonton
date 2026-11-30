//! 插件的开放范围：角色授权的反向视图，只有一个事实源。

use wonton_protocol::AppScope;

use super::{RoleRecord, Roles, RolesError};

impl Roles {
    /// 插件的开放范围是角色授权的反向视图，只有一个事实源。
    pub fn plugin_audience(&self, plugin_id: &str) -> wonton_protocol::PluginAudience {
        wonton_protocol::PluginAudience {
            role_ids: self
                .lock()
                .roles
                .iter()
                .filter(|role| role.permissions.open_apps.allows_plugin(plugin_id))
                .map(|role| role.id.clone())
                .collect(),
        }
    }

    pub fn check_plugin_audience(
        &self,
        audience: &wonton_protocol::PluginAudience,
    ) -> Result<(), RolesError> {
        let stored = self.lock();
        check_audience(&stored.roles, audience)
    }

    /// 同一次写盘只改这个插件在各角色里的勾选，其他应用与 All 不变。
    pub fn set_plugin_audience(
        &self,
        plugin_id: &str,
        audience: &wonton_protocol::PluginAudience,
    ) -> Result<wonton_protocol::PluginAudience, RolesError> {
        let mut stored = self.lock();
        check_audience(&stored.roles, audience)?;
        let mut roles = stored.roles.clone();
        for role in &mut roles {
            if let AppScope::Selected { plugin_ids } = &mut role.permissions.open_apps {
                plugin_ids.retain(|id| id != plugin_id);
                if audience.role_ids.contains(&role.id) {
                    plugin_ids.push(plugin_id.to_owned());
                }
            }
        }
        let result = wonton_protocol::PluginAudience {
            role_ids: roles
                .iter()
                .filter(|role| role.permissions.open_apps.allows_plugin(plugin_id))
                .map(|role| role.id.clone())
                .collect(),
        };
        self.commit(&mut stored, roles)?;
        Ok(result)
    }
}

fn check_audience(
    roles: &[RoleRecord],
    audience: &wonton_protocol::PluginAudience,
) -> Result<(), RolesError> {
    for id in &audience.role_ids {
        let role = roles
            .iter()
            .find(|role| &role.id == id)
            .ok_or_else(|| RolesError::NotFound(id.clone()))?;
        if role.permissions.open_apps == AppScope::Other {
            return Err(RolesError::Invalid(format!("角色 {id} 的应用范围不受支持")));
        }
    }
    Ok(())
}
