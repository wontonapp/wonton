use hyper::{Method, StatusCode};

use super::super::super::tests::{Account, ClusterServer};
use super::WAIT;
use crate::http::{HttpClient, RequestBody};

pub(crate) async fn send_text(server: &ClusterServer, account: &Account, room: &str, body: &str) {
    let txn = crate::secret::random_token();
    let (status, value) = HttpClient::new()
        .request_json(
            Method::PUT,
            &format!(
                "{}/_matrix/client/v3/rooms/{room}/send/m.room.message/{txn}",
                server.address
            ),
            Some(&account.token),
            &[],
            RequestBody::Json(&serde_json::json!({"msgtype": "m.text", "body": body})),
            WAIT,
        )
        .await
        .unwrap();
    assert_eq!(status, StatusCode::OK, "{value}");
}

/// 对方同步到的房间时间线里有没有这条消息。
pub(crate) async fn received(
    server: &ClusterServer,
    account: &Account,
    room: &str,
    body: &str,
) -> Result<(), String> {
    let (_, value) = HttpClient::new()
        .request_json(
            Method::GET,
            &format!("{}/_matrix/client/v3/sync", server.address),
            Some(&account.token),
            &[],
            RequestBody::Empty,
            WAIT,
        )
        .await
        .map_err(|error| format!("同步失败：{error}"))?;
    let events = value["rooms"]["join"][room]["timeline"]["events"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if events
        .iter()
        .any(|event| event["content"]["body"].as_str() == Some(body))
    {
        Ok(())
    } else {
        Err(format!("时间线里还没有：{events:?}"))
    }
}
