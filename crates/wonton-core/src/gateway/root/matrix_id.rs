use super::super::Gateway;

/// 本地用户的 Matrix 用户 ID。配置里还没有 Matrix 时按公开域名拼：`public.base_domain` 和 Matrix 的
/// `server_name` 同出一个配置项，拼出来的和 `Matrix::user_id` 同形。
pub(crate) fn matrix_user_id(gateway: &Gateway, username: &str) -> String {
    match &gateway.matrix {
        Some(matrix) => matrix.user_id(username),
        None => format!("@{username}:{}", gateway.public.base_domain),
    }
}
