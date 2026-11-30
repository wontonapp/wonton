//! 用访问令牌向服务器查它绑定的用户和设备。

use matrix_sdk::reqwest;
use matrix_sdk::ruma::{OwnedDeviceId, OwnedUserId};

use super::SessionConfig;
use crate::{Error, Result};

pub(super) async fn access_token_identity(
    config: &SessionConfig,
    token: &str,
) -> Result<(OwnedUserId, OwnedDeviceId)> {
    crate::platform_tls::check_url(&config.homeserver_url).map_err(Error::Transport)?;
    let mut http = reqwest::Client::builder();
    if let Some(proxy) = &config.proxy {
        http = http.proxy(
            reqwest::Proxy::all(proxy)
                .map_err(|error| Error::InvalidInput(format!("Matrix 代理地址无效：{error}")))?,
        );
    }
    let url = format!(
        "{}/_matrix/client/v3/account/whoami",
        config.homeserver_url.trim_end_matches('/')
    );
    let response = http
        .build()
        .map_err(|error| Error::Transport(format!("建立 Matrix HTTP 客户端失败：{error}")))?
        .get(url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|error| Error::Transport(format!("查询 Matrix 令牌身份失败：{error}")))?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(|error| Error::Transport(format!("读取 Matrix 身份响应失败：{error}")))?;
    let body: serde_json::Value = serde_json::from_slice(&bytes).map_err(|error| {
        Error::Upstream(format!(
            "Matrix 身份响应不是 JSON（HTTP {status}）：{error}"
        ))
    })?;
    if !status.is_success() {
        let message = body["error"]
            .as_str()
            .unwrap_or("Matrix 拒绝了这个访问令牌")
            .to_owned();
        return Err(match status.as_u16() {
            401 | 403 => Error::Unauthorized {
                errcode: body["errcode"].as_str().unwrap_or_default().to_owned(),
                message,
            },
            400 => Error::InvalidInput(message),
            _ => Error::Upstream(format!("HTTP {status}: {message}")),
        });
    }
    let user_id = body["user_id"]
        .as_str()
        .ok_or_else(|| Error::Upstream("Matrix 身份响应缺少 user_id".to_owned()))?
        .parse::<OwnedUserId>()
        .map_err(|error| Error::InvalidInput(format!("Matrix user_id 无效：{error}")))?;
    let device_id: OwnedDeviceId = body["device_id"]
        .as_str()
        .ok_or_else(|| Error::Upstream("Matrix 身份响应缺少 device_id".to_owned()))?
        .into();
    Ok((user_id, device_id))
}
