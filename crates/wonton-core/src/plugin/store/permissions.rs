use super::super::manifest::{ManifestError, Permission};
use super::{EnabledPermission, OpenedBy};

/// 解析请求里的权限写法。
pub fn parse_permissions(values: &[String]) -> Result<Vec<Permission>, ManifestError> {
    values
        .iter()
        .map(|value| value.parse::<Permission>())
        .collect()
}

/// 打开的可选项里的权限名。
pub fn permission_set(items: &[EnabledPermission]) -> Vec<Permission> {
    items.iter().map(|item| item.permission.clone()).collect()
}

/// 解析请求里打开了的可选项，带上打开的时间和人。
pub fn parse_enabled(
    values: &[String],
    opened_by: OpenedBy,
    since: u64,
) -> Result<Vec<EnabledPermission>, ManifestError> {
    values
        .iter()
        .map(|value| {
            Ok(EnabledPermission {
                permission: value.parse::<Permission>()?,
                since,
                opened_by: opened_by.clone(),
            })
        })
        .collect()
}
