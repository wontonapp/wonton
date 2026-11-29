use std::time::Duration;

use hyper::{Method, StatusCode};

use super::cluster::ClusterServer;
use crate::http::{HttpClient, RequestBody};

const WAIT: Duration = Duration::from_secs(15);

pub(crate) async fn wait_ready(base: &str) {
    let http = HttpClient::new();
    // 共享 CI 主机过载时 Tuwunel 打开 RocksDB 就能花一分钟以上：等宽一点，别把慢当没起来。
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    while std::time::Instant::now() < deadline {
        if let Ok((StatusCode::OK, _)) = http
            .json(
                Method::GET,
                &format!("{base}/_matrix/client/versions"),
                None,
                WAIT,
            )
            .await
        {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    panic!("Tuwunel 没有就绪：{base}");
}

/// 共享密钥注册一个普通用户，返回访问令牌和用户 ID（Synapse 兼容的管理接口，ADR-0009）。
pub(crate) async fn register_user(
    http: &HttpClient,
    base: &str,
    shared_secret: &str,
    user: &str,
    admin: bool,
) -> Account {
    use aws_lc_rs::hmac;
    let (status, value) = http
        .json(
            Method::GET,
            &format!("{base}/_synapse/admin/v1/register"),
            None,
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(status, StatusCode::OK, "{value}");
    let nonce = value["nonce"].as_str().expect("有 nonce").to_owned();
    let password = crate::secret::random_token();
    // 签名字段最后一栏是管理员标记（admin.rs）。
    let role = if admin { "admin" } else { "notadmin" };
    let message = [nonce.as_str(), user, password.as_str(), role].join("\0");
    let key = hmac::Key::new(
        hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        shared_secret.as_bytes(),
    );
    let mac: String = hmac::sign(&key, message.as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let (status, value) = http
        .json(
            Method::POST,
            &format!("{base}/_synapse/admin/v1/register"),
            Some(&serde_json::json!({
                "nonce": nonce,
                "username": user,
                "password": password,
                "mac": mac,
            })),
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(status, StatusCode::OK, "{value}");
    Account {
        token: value["access_token"].as_str().expect("有令牌").to_owned(),
        user_id: value["user_id"].as_str().expect("有用户 ID").to_owned(),
    }
}

pub(crate) struct Account {
    pub(crate) token: String,
    pub(crate) user_id: String,
}

pub(crate) async fn create_room(server: &ClusterServer, account: &Account) -> String {
    let http = HttpClient::new();
    let (_, value) = http
        .request_json(
            Method::POST,
            &format!("{}/_matrix/client/v3/createRoom", server.address),
            Some(&account.token),
            &[],
            RequestBody::Json(&serde_json::json!({"preset": "private_chat"})),
            WAIT,
        )
        .await
        .unwrap();
    value["room_id"].as_str().expect("有房间 ID").to_owned()
}

/// 邀请；被本机名单拒绝时返回带原因的错误（同步 403）。
pub(crate) async fn invite(
    server: &ClusterServer,
    account: &Account,
    room: &str,
    user_id: &str,
) -> Result<(), String> {
    let http = HttpClient::new();
    let (status, value) = http
        .request_json(
            Method::POST,
            &format!("{}/_matrix/client/v3/rooms/{room}/invite", server.address),
            Some(&account.token),
            &[],
            RequestBody::Json(&serde_json::json!({"user_id": user_id})),
            WAIT,
        )
        .await
        .map_err(|error| format!("请求失败：{error}"))?;
    if status == StatusCode::OK {
        return Ok(());
    }
    Err(format!(
        "邀请返回 {status}：{}",
        value["error"].as_str().unwrap_or_default()
    ))
}

/// 对端用户接受邀请并加入：跨机握手走通的唯一客户端可见证据。
pub(crate) async fn join(server: &ClusterServer, token: &str, room: &str) -> Result<(), String> {
    let http = HttpClient::new();
    // 同步拿到邀请，再加入。
    let (_, value) = http
        .request_json(
            Method::GET,
            &format!("{}/_matrix/client/v3/sync", server.address),
            Some(token),
            &[],
            RequestBody::Empty,
            WAIT,
        )
        .await
        .map_err(|error| format!("同步失败：{error}"))?;
    let invited = value["rooms"]["invite"]
        .as_object()
        .map(|rooms| rooms.keys().any(|id| id == room))
        .unwrap_or(false);
    if !invited {
        return Err(format!("没等到房间 {room} 的邀请"));
    }
    let (status, value) = http
        .request_json(
            Method::POST,
            &format!("{}/_matrix/client/v3/rooms/{room}/join", server.address),
            Some(token),
            &[],
            RequestBody::Json(&serde_json::json!({})),
            WAIT,
        )
        .await
        .map_err(|error| format!("加入失败：{error}"))?;
    if status == StatusCode::OK {
        return Ok(());
    }
    Err(format!(
        "加入返回 {status}：{}",
        value["error"].as_str().unwrap_or_default()
    ))
}
