//! 清单级别的权限约束：`optional_permissions` 和按插件类型的限制。

use super::super::super::languages::Languages;
use super::super::super::manifest::{Manifest, ManifestError, ManifestExt, Permission, PluginKind};
use super::super::fields::{CapabilityRisk, is_fixed_device, may_be_optional, risk};
use crate::l10n::text;

/// `optional_permissions` 的键和 `off_loss`：在允许名单里、不和必需的重复、每种语言都写了。
pub fn validate_optional(manifest: &Manifest, langs: &Languages) -> Result<(), ManifestError> {
    for (permission, optional) in &manifest.optional_permissions {
        if !may_be_optional(permission) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-install-optional-not-allowed",
                &[("permission", permission.to_string().into())],
            )));
        }
        if manifest.permissions.contains(permission) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-install-optional-declared-twice",
                &[("permission", permission.to_string().into())],
            )));
        }
        let complete = ["zh", "en"].iter().all(|lang| {
            optional
                .off_loss
                .get(*lang)
                .is_some_and(|text| !text.trim().is_empty())
        });
        if !complete {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-install-optional-off-loss",
                &[("permission", permission.to_string().into())],
            )));
        }
    }
    Ok(())
}

/// 清单级别的权限约束。
pub fn validate_manifest(manifest: &Manifest, langs: &Languages) -> Result<(), ManifestError> {
    let restricted = manifest.kind == PluginKind::Agent
        || manifest.permissions.contains(&Permission::MatrixBot)
        || manifest.bots.is_some();
    if restricted
        && let Some(permission) = manifest.all_permissions().find(|permission| {
            matches!(
                risk(permission),
                Some(CapabilityRisk::VeryHigh | CapabilityRisk::Highest)
            )
        })
    {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-install-priv-agent-high-risk",
            &[("permission", permission.to_string().into())],
        )));
    }
    if let Some(permission) = manifest
        .all_permissions()
        .find_map(|permission| match permission {
            Permission::Device { path } if !is_fixed_device(path) => Some(path),
            _ => None,
        })
    {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-install-priv-fixed-device",
            &[("permission", permission.into())],
        )));
    }
    Ok(())
}
