use crate::owner;

use super::types::{ConfigError, MatrixConfig, invalid};

/// 基础域名：小写、不能是留给插件内部网络的 `.wonton.internal`。
pub(super) fn base_domain(value: String) -> Result<String, ConfigError> {
    if !is_domain(&value) {
        return Err(invalid(
            "WONTON_BASE_DOMAIN",
            "必须是小写域名，如 wonton.localhost",
        ));
    }
    if value == "wonton.internal" || value.ends_with(".wonton.internal") {
        return Err(invalid(
            "WONTON_BASE_DOMAIN",
            "不能用 wonton.internal：它留给插件网络里的内部别名",
        ));
    }
    Ok(value)
}

/// 主人的用户名和时区的规则。`wonton-core init` 也查：安装脚本在启动容器前就能报错。
pub fn check_owner_settings(get: &impl Fn(&str) -> Option<String>) -> Result<(), ConfigError> {
    let check = |name: &'static str, rule: fn(&str) -> Result<(), String>| match get(name) {
        Some(value) => rule(&value).map_err(|message| ConfigError::Invalid { name, message }),
        None => Ok(()),
    };
    check("WONTON_OWNER_NAME", owner::check_username)?;
    check("TZ", owner::check_time_zone)
}

/// `WONTON_MATRIX_URL` 设了就要同时给出签发私钥和注册共享密钥；都没设表示核心不接 Matrix。
pub(super) fn matrix_config(
    get: &impl Fn(&str) -> Option<String>,
    base_domain: &str,
) -> Result<Option<MatrixConfig>, ConfigError> {
    let Some(url) = get("WONTON_MATRIX_URL") else {
        let stray = [
            "WONTON_MATRIX_JWT_KEY",
            "WONTON_MATRIX_JWT_KEY_FILE",
            "WONTON_MATRIX_REGISTRATION_SECRET",
            "WONTON_MATRIX_REGISTRATION_SECRET_FILE",
            "WONTON_MATRIX_SERVER_NAME_FILE",
        ]
        .into_iter()
        .find(|name| get(name).is_some());
        return match stray {
            Some(name) => Err(invalid(name, "设了它就要同时设 WONTON_MATRIX_URL")),
            None => Ok(None),
        };
    };
    let required = |name: &'static str, file: &'static str| {
        secret_value(get, name, file)?.ok_or(ConfigError::Missing(name))
    };
    Ok(Some(MatrixConfig {
        url: provider_url("WONTON_MATRIX_URL", &url)?,
        server_name: secret_value(
            get,
            "WONTON_MATRIX_SERVER_NAME",
            "WONTON_MATRIX_SERVER_NAME_FILE",
        )?
        .unwrap_or_else(|| base_domain.to_owned()),
        jwt_key: required("WONTON_MATRIX_JWT_KEY", "WONTON_MATRIX_JWT_KEY_FILE")?,
        registration_secret: required(
            "WONTON_MATRIX_REGISTRATION_SECRET",
            "WONTON_MATRIX_REGISTRATION_SECRET_FILE",
        )?,
    }))
}

/// 密钥可以直接给值，也可以给存着它的文件（`<名字>_FILE`）：正式安装时密钥放在只有 root 读得了的文件里，不进
/// 环境变量（`docker inspect` 看得到环境变量）。
pub(super) fn secret_value(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    file: &'static str,
) -> Result<Option<String>, ConfigError> {
    match (get(name), get(file)) {
        (Some(_), Some(_)) => Err(invalid(name, &format!("和 {file} 只能设一个"))),
        (Some(value), None) => Ok(Some(value)),
        (None, Some(path)) => std::fs::read_to_string(&path)
            .map(|text| Some(text.trim().to_owned()))
            .map_err(|e| invalid(file, &format!("读不了 {path}：{e}"))),
        (None, None) => Ok(None),
    }
}

/// 把身份提供方、Tuwunel 的内部地址规范化成 `http://主机:端口`，不合法时启动就失败。
pub(super) fn provider_url(name: &'static str, text: &str) -> Result<String, ConfigError> {
    http_authority(text)
        .map(|authority| format!("http://{authority}"))
        .map_err(|message| ConfigError::Invalid { name, message })
}

/// `http://主机[:端口]` 里的 `主机:端口`（没写端口时是 80）。身份提供方、Tuwunel 和核心在同一个内部网络里，
/// 核心的 HTTP 客户端不做 TLS；网关把 `auth.<base>`、`matrix.<base>` 的请求按原路径转发，管理接口的路径也由
/// 核心拼上。
/// 所以只接受 http，不能带路径、查询、片段和用户信息。错误信息里不回显地址，免得把密码写进日志。
pub fn http_authority(url: &str) -> Result<String, String> {
    let parsed = url::Url::parse(url).map_err(|e| format!("不是合法的地址：{e}"))?;
    if parsed.scheme() != "http" {
        return Err("要用 http://：核心访问内部服务不经 TLS".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("不能带用户名或密码".into());
    }
    if parsed.path() != "/" || parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("只能是 http://主机[:端口]，不能带路径、查询或片段".into());
    }
    let host = parsed.host_str().ok_or("缺少主机名")?;
    let port = parsed.port_or_known_default().unwrap_or(80);
    Ok(format!("{host}:{port}"))
}

fn is_domain(text: &str) -> bool {
    let labels: Vec<&str> = text.split('.').collect();
    labels.len() >= 2
        && !labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit()))
        && labels.iter().all(|l| {
            !l.is_empty()
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}
