//! 共用夹具：推送服务的替身、已配对设备和它的推送登记、Tuwunel 通知，以及用设备的私钥解开推送。

pub(super) use super::super::*;
pub(super) use std::net::SocketAddr;
pub(super) use std::os::unix::fs::PermissionsExt;
pub(super) use std::sync::{Arc, Mutex};

pub(super) use axum::Router;
pub(super) use axum::body::Bytes;
pub(super) use axum::extract::{OriginalUri, State};
pub(super) use axum::http::{HeaderMap, StatusCode};
pub(super) use base64::Engine as _;
pub(super) use base64::engine::general_purpose::URL_SAFE_NO_PAD;
pub(super) use iroh::SecretKey;
pub(super) use serde_json::json;
pub(super) use tokio::net::TcpListener;
pub(super) use web_push_native::{Auth, p256};

pub(super) use wonton_protocol::{DevicePayload, MAX_BODY_CHARS, PushMessageType};

/// RFC 8291 附录 A 里设备（用户代理）的密钥。
pub(super) const UA_PRIVATE: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
pub(super) const UA_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
pub(super) const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

/// Tuwunel 完整格式里带着的正文：进推送明文，推送服务只看到密文。
pub(super) const SECRET_BODY: &str = "今晚的会议改到八点";

pub(super) struct Received {
    pub(super) uri: String,
    pub(super) headers: HeaderMap,
    pub(super) body: Bytes,
}

/// 推送服务的替身：记下收到的请求，按 `status` 回话。
pub(super) struct PushService {
    pub(super) addr: SocketAddr,
    pub(super) received: Arc<Mutex<Vec<Received>>>,
    pub(super) status: Arc<Mutex<StatusCode>>,
}

#[derive(Clone)]
pub(super) struct Recorder {
    pub(super) received: Arc<Mutex<Vec<Received>>>,
    pub(super) status: Arc<Mutex<StatusCode>>,
}

pub(super) async fn record(
    State(recorder): State<Recorder>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    recorder.received.lock().unwrap().push(Received {
        uri: uri.to_string(),
        headers,
        body,
    });
    *recorder.status.lock().unwrap()
}

impl PushService {
    pub(super) async fn start() -> Self {
        let recorder = Recorder {
            received: Arc::default(),
            status: Arc::new(Mutex::new(StatusCode::CREATED)),
        };
        let app = Router::new().fallback(record).with_state(recorder.clone());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self {
            addr,
            received: recorder.received,
            status: recorder.status,
        }
    }

    pub(super) fn endpoint(&self) -> String {
        format!("http://{}/upWonton123?up=1", self.addr)
    }

    pub(super) fn answer(&self, status: StatusCode) {
        *self.status.lock().unwrap() = status;
    }

    pub(super) fn take(&self) -> Vec<Received> {
        std::mem::take(&mut *self.received.lock().unwrap())
    }
}

/// 一台已配对、已登记推送的设备，和它的推送服务。
pub(super) struct Home {
    pub(super) push: Push,
    pub(super) server: EndpointId,
    pub(super) devices: Arc<Devices>,
    pub(super) device: EndpointId,
    pub(super) pushkey: String,
    pub(super) service: PushService,
    pub(super) dir: tempfile::TempDir,
}

impl Home {
    pub(super) async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let devices = Arc::new(Devices::open(dir.path().join("devices.json")).unwrap());
        let device = SecretKey::generate().public();
        devices.add(device, None).unwrap();
        let server = SecretKey::generate().public();
        let push = Push::open(dir.path().join("push.json"), devices.clone(), server, None).unwrap();
        let service = PushService::start().await;
        let subscription = Subscription::new(&service.endpoint(), UA_PUBLIC, AUTH).unwrap();
        let pushkey = push.register(device, subscription).unwrap().pushkey;
        Self {
            push,
            server,
            devices,
            device,
            pushkey,
            service,
            dir,
        }
    }
}

/// Tuwunel 完整格式的一条通知（ruma 的 `send_event_notification`）。
pub(super) fn notification(pushkey: &str) -> Notification {
    let request: NotifyRequest = serde_json::from_value(json!({
        "notification": {
            "event_id": "$reply-1", "room_id": "!bot:wonton.localhost",
            "type": "m.room.message", "sender": "@hermes:wonton.localhost",
            "sender_display_name": "Hermes", "room_name": "Hermes 主房间", "prio": "high",
            "content": {"msgtype": "m.text", "body": SECRET_BODY},
            "counts": {"unread": 1},
            "devices": [{"app_id": "app.wonton.android", "pushkey": pushkey, "pushkey_ts": 1, "data": {}}],
        }
    }))
    .unwrap();
    request.notification
}

/// 设备用自己的私钥和认证密钥解开推送，和 UnifiedPush 连接库做的一样。
pub(super) fn decrypt(body: &[u8]) -> DevicePayload {
    let secret = p256::SecretKey::from_slice(&URL_SAFE_NO_PAD.decode(UA_PRIVATE).unwrap()).unwrap();
    let auth = Auth::clone_from_slice(&URL_SAFE_NO_PAD.decode(AUTH).unwrap());
    let plaintext = web_push_native::decrypt(body.to_vec(), &secret, &auth).unwrap();
    serde_json::from_slice(&plaintext).unwrap()
}

pub(super) fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

/// 任意事件类型和内容的一条通知。
pub(super) fn notification_with(
    pushkey: &str,
    event_type: &str,
    content: serde_json::Value,
) -> Notification {
    let request: NotifyRequest = serde_json::from_value(json!({
        "notification": {
            "event_id": "$reply-1", "room_id": "!bot:wonton.localhost",
            "type": event_type, "sender": "@hermes:wonton.localhost",
            "sender_display_name": "Hermes", "room_name": "Hermes 主房间",
            "content": content,
            "devices": [{"app_id": "app.wonton.android", "pushkey": pushkey}],
        }
    }))
    .unwrap();
    request.notification
}

/// 设备用自己的私钥解开推送，拿到原始明文（确认推送不是房间消息，按 JSON 看）。
pub(super) fn decrypt_raw(body: &[u8]) -> serde_json::Value {
    let secret = p256::SecretKey::from_slice(&URL_SAFE_NO_PAD.decode(UA_PRIVATE).unwrap()).unwrap();
    let auth = Auth::clone_from_slice(&URL_SAFE_NO_PAD.decode(AUTH).unwrap());
    let plaintext = web_push_native::decrypt(body.to_vec(), &secret, &auth).unwrap();
    serde_json::from_slice(&plaintext).unwrap()
}
