//! 表本身的约束：不能越过核心支持的版本，并且和照规范手抄的期望清单逐条一致。

use super::*;

/// 表里的版本不能比这份核心支持的新：那样的字段这份核心自己也读不懂。
#[test]
fn the_table_does_not_reach_past_the_core() {
    assert!(TABLE.iter().all(|(since, _)| *since <= SPEC_VERSION));
}

#[test]
fn the_supported_spec_version_covers_the_newest_table_entry() {
    assert!(TABLE.iter().all(|(since, _)| *since <= SPEC_VERSION));
}

/// 表里一行的名字，照规范“各版本新增的字段”的措辞起，好对着抄。
fn label(added: &Added) -> String {
    let path = |path: &[&str]| {
        path.iter()
            .map(|part| if *part == "*" { "<名字>" } else { *part })
            .collect::<Vec<_>>()
            .join(".")
    };
    match added {
        Added::Field(pathed) => format!("x-wonton.{}", path(pathed)),
        Added::Value(field, value) => format!("x-wonton.{field}: {value}"),
        Added::ValueAt(pathed, value) => format!("x-wonton.{}: {value}", path(pathed)),
        Added::GenericProvides => "x-wonton.provides.<能力>".to_owned(),
        Added::Permission(name) => format!("permission {name}"),
        Added::RetiredPermission(name) => format!("permission {name} 退役"),
        Added::ServiceKey(key) => format!("services {key}"),
        Added::Variable(name) => format!("variable {name}"),
        Added::NetworkModeService => "network_mode: service:<服务名>".to_owned(),
        Added::NoNewPrivilegesWithoutPermission => {
            "security_opt no-new-privileges 不用 security.opt".to_owned()
        }
        Added::ProxyRole => "代登录模板 {role}".to_owned(),
        Added::AutomaticWebuiHealth => "无健康检查的 webui 服务由核心代探测".to_owned(),
    }
}

/// 照 wonton-docs 的 plugin-spec.md“各版本新增的字段”手抄的期望清单：表一改这里就红，提醒
/// 同步改这份清单和规范的对应版本节（规范在另一个仓库，测试读不到）。
///
/// 有意不进表的（规范那一节写了、这里没有）：
/// - `webui.oidc.owner_groups`（0.7）、`webui.friends`（0.9）：0.13 已删，现代核心按未知字段拒绝，
///   加下限只会多报一条误导的“升到 0.7/0.9”。
/// - `WONTON_PERMISSION_*`（0.8）：名字带变量没法精确匹配；引用它的清单必然声明了
///   `optional_permissions`（0.8 的字段），由那条间接拦住。
/// - `WONTON_MATRIX_ALLOWED_USERS`（0.9 改名）：规范让作者用
///   `${WONTON_MATRIX_ALLOWED_USERS:-${WONTON_MATRIX_OWNER}}` 兼容旧核心、`spec` 保持旧版，
///   加下限会把这条官方兼容写法误报出来。
/// - `WONTON_OWNER_EMAIL` 和 `{email}` 的取值（0.11）：一律内部邮箱是语义收紧，不是新写法。
/// - `requirements.gpu.vendors` 的顺序（0.14）：行为约束，不是清单语法。
/// - 确认卡片的 `origin`（0.13）：规范明说是调用时的写法，清单不必改 `spec`。
/// - `WONTON_SHARE_<名称>`（0.9）：名字带变量没法精确匹配，声明它的 `webui.friends` 又已删，
///   两头都拦不住，是已知缺口。
const EXPECTED: &[(&str, &str)] = &[
    // 0.7
    ("0.7", "x-wonton.webui.cross_origin_isolated"),
    ("0.7", "x-wonton.webui.oidc.post_logout_paths"),
    ("0.7", "x-wonton.mcp.headers"),
    ("0.7", "x-wonton.mcp.tools"),
    ("0.7", "x-wonton.bot.avatars"),
    ("0.7", "x-wonton.bot.chat_layout"),
    ("0.7", "x-wonton.provides.egress_proxy"),
    ("0.7", "x-wonton.provides.models.providers"),
    ("0.7", "permission egress.proxy"),
    ("0.7", "permission plugins.health"),
    ("0.7", "services mem_limit"),
    ("0.7", "services mem_reservation"),
    ("0.7", "services cpus"),
    ("0.7", "services cpu_shares"),
    ("0.7", "services pids_limit"),
    ("0.7", "services cap_drop"),
    ("0.7", "network_mode: service:<服务名>"),
    ("0.7", "security_opt no-new-privileges 不用 security.opt"),
    // 0.8
    ("0.8", "x-wonton.optional_permissions"),
    ("0.8", "x-wonton.secrets.<名字>.show_owner"),
    ("0.8", "x-wonton.secrets.<名字>.input"),
    // 0.9
    ("0.9", "代登录模板 {role}"),
    ("0.9", "variable WONTON_BOT_NAME"),
    ("0.9", "variable WONTON_BOT_DATA"),
    // 0.10
    ("0.10", "x-wonton.runtime"),
    ("0.10", "x-wonton.agent.skills.mount"),
    // 0.11
    ("0.11", "x-wonton.tunnel.ports"),
    ("0.11", "x-wonton.setup"),
    ("0.11", "x-wonton.requires"),
    ("0.11", "x-wonton.wants"),
    ("0.11", "x-wonton.provides.<能力>"),
    ("0.11", "variable WONTON_SMTP_HOST"),
    ("0.11", "variable WONTON_SMTP_PORT"),
    ("0.11", "variable WONTON_MAIL_FROM"),
    // 0.12
    ("0.12", "x-wonton.settings"),
    ("0.12", "x-wonton.runtime: static_web"),
    ("0.12", "x-wonton.runtime: link"),
    ("0.12", "x-wonton.static_web"),
    ("0.12", "x-wonton.link"),
    ("0.12", "x-wonton.provides.<名字>.mount"),
    // 0.13
    ("0.13", "x-wonton.webui.accounts"),
    ("0.13", "x-wonton.webui.oidc.admin_groups"),
    ("0.13", "x-wonton.webui.oidc.role_claim"),
    ("0.13", "x-wonton.webui.health"),
    // 0.14
    ("0.14", "x-wonton.install_timeout_secs"),
    (
        "0.14",
        "x-wonton.secrets.<名字>.generate.encoding: base64url",
    ),
    ("0.14", "variable WONTON_GATEWAY_CIDR"),
    ("0.14", "variable WONTON_APP_HOST"),
    ("0.14", "x-wonton.matrix_widget"),
    ("0.14", "x-wonton.license_url"),
    ("0.14", "x-wonton.gpu.images"),
    ("0.14", "variable WONTON_GPU_VENDOR"),
    ("0.14", "x-wonton.clients"),
    ("0.14", "x-wonton.webui.guests"),
    ("0.14", "permission network.clients"),
    ("0.14", "variable WONTON_EXTERNAL_URL"),
    ("0.14", "x-wonton.devices"),
    ("0.14", "permission devices.disk"),
    // 0.15
    ("0.15", "x-wonton.remote_mcp"),
    ("0.15", "无健康检查的 webui 服务由核心代探测"),
    ("0.15", "variable WONTON_BOT_AI_LEVEL"),
    // 0.16
    ("0.16", "x-wonton.provides.<名字>.operations"),
    ("0.16", "x-wonton.provides.<名字>.kinds"),
    ("0.16", "permission models 退役"),
    // 0.17
    ("0.17", "x-wonton.provides.<名字>.browse"),
    ("0.17", "x-wonton.subtitle"),
    ("0.17", "x-wonton.agent.models"),
];

#[test]
fn the_table_matches_the_expected_per_version_list() {
    let generated: Vec<(String, String)> = TABLE
        .iter()
        .map(|(since, added)| (since.to_string(), label(added)))
        .collect();
    let expected: Vec<(String, String)> = EXPECTED
        .iter()
        .map(|(since, name)| (since.to_string(), name.to_string()))
        .collect();
    assert_eq!(
        generated, expected,
        "spec_floor 表和期望清单不一致：先改这份清单，再同步 wonton-docs 的 plugin-spec.md“各版本新增的字段”"
    );
}
