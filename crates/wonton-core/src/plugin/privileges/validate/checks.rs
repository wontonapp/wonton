//! 各字段校验共用的已用权限记录，以及清单声明和 Compose 字段的双向核对。

use std::collections::BTreeSet;

use super::super::super::languages::Languages;
use super::super::super::manifest::{Manifest, Permission};
use super::super::errors::ServiceError;
use crate::l10n::text;

#[derive(Default)]
pub(super) struct UsedPrivileges {
    pub(super) caps: BTreeSet<String>,
    pub(super) devices: BTreeSet<String>,
    pub(super) host: bool,
    pub(super) pid: bool,
    pub(super) ipc: bool,
    pub(super) security: bool,
    pub(super) privileged: bool,
    pub(super) socket: bool,
}

pub(super) fn require(
    manifest: &Manifest,
    permission: Permission,
    service: &str,
    field: &str,
    langs: &Languages,
) -> Result<(), ServiceError> {
    if manifest.permissions.contains(&permission)
        || manifest.optional_permissions.contains_key(&permission)
    {
        Ok(())
    } else {
        Err(ServiceError::new(
            service,
            text(
                langs,
                "plugin-install-priv-field-requires",
                &[
                    ("field", field.into()),
                    ("permission", permission.to_string().into()),
                ],
            ),
        ))
    }
}

pub(super) fn check_declared(
    manifest: &Manifest,
    permission: Permission,
    used: bool,
    field: &str,
    langs: &Languages,
) -> Result<(), ServiceError> {
    if (manifest.permissions.contains(&permission)
        || manifest.optional_permissions.contains_key(&permission))
        && !used
    {
        Err(ServiceError::new(
            "*",
            text(
                langs,
                "plugin-install-priv-missing-field",
                &[
                    ("permission", permission.to_string().into()),
                    ("field", field.into()),
                ],
            ),
        ))
    } else {
        Ok(())
    }
}
