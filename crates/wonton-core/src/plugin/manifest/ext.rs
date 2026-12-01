use super::bots::validate_bots;
use super::locales::require_locales;
use super::tunnel::validate_tunnel;
use super::version::is_semver;
use super::webui::validate_webui;
use super::*;

impl ManifestExt for Manifest {
    /// 容器拿不拿得到主人的身份变量。
    fn gets_owner_identity(&self) -> bool {
        self.permissions.contains(&Permission::OwnerIdentity)
    }

    /// 声明过的全部权限：必需的在前，可选的按权限名。校验按它遍历。
    fn all_permissions(&self) -> impl Iterator<Item = &Permission> {
        self.permissions
            .iter()
            .chain(self.optional_permissions.keys())
    }

    /// 一项权限是不是声明成可选、默认关。
    fn optional_permission(&self, permission: &Permission) -> Option<&OptionalPermission> {
        self.optional_permissions.get(permission)
    }

    /// 生效集：必需权限加上现在开着的可选项。
    fn effective_permissions(&self, enabled: &[Permission]) -> Vec<Permission> {
        self.permissions
            .iter()
            .chain(
                enabled
                    .iter()
                    .filter(|permission| self.optional_permissions.contains_key(*permission)),
            )
            .cloned()
            .collect()
    }

    /// 校验 serde 表达不了的规则。服务名是否存在由 [`super::super::package`] 对照 compose 检查。
    /// `langs` 只用于给按语言写的校验错误选语言，文字本身在各自模块里。
    fn validate(&self, langs: &Languages) -> Result<(), ManifestError> {
        if !is_semver(&self.version) {
            return Err(ManifestError::InvalidVersion(self.version.clone()));
        }
        require_locales("title", &self.title)?;
        require_locales("description", &self.description)?;
        super::super::store_info::validate(self, langs)?;
        super::super::manifest_agent::validate(self)?;
        validate_bots(self)?;
        super::super::privileges::validate_manifest(self, langs)?;
        super::super::privileges::validate_optional(self, langs)?;
        super::super::gpu::validate(self, langs)?;
        super::super::manifest_gpu_images::validate(self, langs)?;
        super::super::device::validate(self, langs)?;
        super::super::requirements::validate(self, langs)?;
        super::super::install_notes::validate_install_timeout(self)?;
        super::super::lan::validate(self, langs)?;
        super::super::manifest_clients::validate(self, langs)?;
        validate_tunnel(self)?;
        super::super::provides::validate(self, langs)?;
        super::super::capabilities::validate(self, langs)?;
        super::super::manifest_browse::validate(self)?;
        super::super::manifest_static::validate(self)?;
        super::super::manifest_widget::validate(self)?;
        super::super::manifest_remote::validate(self, langs)?;
        super::super::proxy_auth::validate(self, langs)?;
        super::super::proxy_auth::validate_mcp_headers(self, langs)?;
        if let Some(webui) = &self.webui {
            validate_webui(webui, self.runtime)?;
        }
        if let Some(mcp) = &self.mcp {
            super::super::manifest_mcp::validate(mcp)?;
        }
        manifest_tabs::validate(self.tabs.as_deref(), self.webui.as_ref())?;
        self.secrets
            .iter()
            .try_for_each(|(n, s)| super::super::secret_spec::validate_secret(n, s))
    }
}
