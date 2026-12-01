//! 成员和请求的显示行：配上角色名和模板；码过期按本机时间算。

use wonton_protocol::{JoinRequestRow, MemberCode, MemberList, MemberRow, RoleDef};

/// 成员记录配上角色名和模板；码过期按本机时间算。
pub(super) fn member_items(list: MemberList, roles: &[RoleDef]) -> Vec<MemberRow> {
    let now = now_ms();
    list.members
        .into_iter()
        .filter(|member| member.status != wonton_protocol::MemberStatus::Removed)
        .map(|member| {
            let role = roles.iter().find(|role| role.id == member.role_id);
            MemberRow {
                code: member
                    .pairing_code_expires_at_ms
                    .map(|expires_at_ms| MemberCode {
                        expires_at_ms,
                        expired: expires_at_ms <= now,
                    }),
                role_name: role.map(|role| role.name.clone()),
                role_template: role.and_then(|role| role.template),
                username: member.username,
                user_id: member.user_id,
                display_name: member.display_name,
                email: member.email,
                status: member.status,
                role_id: member.role_id,
                private_bot: member.private_bot,
            }
        })
        .collect()
}

pub(super) fn request_items(
    list: wonton_protocol::JoinRequestList,
    roles: &[RoleDef],
) -> Vec<JoinRequestRow> {
    let mut rows: Vec<JoinRequestRow> = list
        .requests
        .into_iter()
        .map(|request| {
            let role = roles.iter().find(|role| role.id == request.role_id);
            JoinRequestRow {
                role_name: role.map(|role| role.name.clone()),
                role_template: role.and_then(|role| role.template),
                id: request.id,
                username: request.username,
                display_name: request.display_name,
                role_id: request.role_id,
                device_name: request.device_name,
                requested_at_ms: request.requested_at_ms,
            }
        })
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.requested_at_ms));
    rows
}

pub(super) fn apply_roles(rows: &mut [MemberRow], roles: &[RoleDef]) {
    for row in rows {
        let role = roles.iter().find(|role| role.id == row.role_id);
        row.role_name = role.map(|role| role.name.clone());
        row.role_template = role.and_then(|role| role.template);
    }
}

pub(super) fn apply_role_names(rows: &mut [JoinRequestRow], roles: &[RoleDef]) {
    for row in rows {
        let role = roles.iter().find(|role| role.id == row.role_id);
        row.role_name = role.map(|role| role.name.clone());
        row.role_template = role.and_then(|role| role.template);
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}
