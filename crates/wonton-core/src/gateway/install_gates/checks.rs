//! 装卸接口在读请求体前的门槛检查。

use axum::response::{IntoResponse, Response};
use hyper::StatusCode;
use hyper::header::HeaderValue;
use wonton_protocol::{Gate, PERMISSION_REQUIRED, PermissionItem, PermissionRequired};

use super::super::pages::ERROR_HEADER;
use super::super::{Gateway, Person};

/// 403 `permission_required`，带缺的那一项：不能装的人缺“装、删、升级应用”，要管理员批的人
/// 想改权限缺的是主人（ADR-0057）。
pub(super) fn permission_required(missing: PermissionItem) -> Response {
    let mut response = (
        StatusCode::FORBIDDEN,
        axum::Json(PermissionRequired { missing }),
    )
        .into_response();
    response
        .headers_mut()
        .insert(ERROR_HEADER, HeaderValue::from_static(PERMISSION_REQUIRED));
    response
}

/// 不能装的人在读请求体之前就被挡下（ADR-0088）。
pub(crate) fn deny_check(gateway: &Gateway, person: &Person) -> Option<Response> {
    match gateway.permissions(person).install_apps {
        Gate::Allow | Gate::AskAdmin => None,
        Gate::Deny | Gate::Other => Some(permission_required(PermissionItem::InstallApps)),
    }
}
