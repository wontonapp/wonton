use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Extension;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Json, Response};
use hyper::{HeaderMap, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Gateway, TunnelPeer, failed, resource_pin, unauthorized};
use crate::gateway::api::error_response;

/// 同时留着的界面调用结果。
const MAX_CALLS: usize = 64;
/// 结果留这么久，页面没来取也清掉。
const KEEP_CALL: Duration = Duration::from_secs(10 * 60);

struct Call {
    done: bool,
    result: Option<Value>,
    error: Option<(String, String)>,
    created: Instant,
}

/// 界面发起的工具调用：先返回标识，页面轮询结果。确认可能要等主人，所以不在请求里等。
#[derive(Default)]
pub(crate) struct AppCalls {
    calls: Mutex<HashMap<String, Call>>,
    /// 界面发消息用的主人会话：核心跑着就一直复用这一台设备，不每条消息登进登出刷设备列表。
    owner_session: tokio::sync::Mutex<Option<crate::matrix::Login>>,
}

/// 界面替主人发消息用的设备名。
const APP_SENDER_DEVICE: &str = "Wonton 核心（界面发消息）";

impl AppCalls {
    fn start(&self, id: &str) {
        let mut calls = self.calls.lock().expect("界面调用表锁中毒");
        calls.retain(|_, call| call.created.elapsed() < KEEP_CALL);
        if calls.len() >= MAX_CALLS
            && let Some(oldest) = calls
                .iter()
                .min_by_key(|(_, call)| call.created)
                .map(|(id, _)| id.clone())
        {
            calls.remove(&oldest);
        }
        calls.insert(
            id.to_owned(),
            Call {
                done: false,
                result: None,
                error: None,
                created: Instant::now(),
            },
        );
    }

    fn finish(&self, id: &str, result: Value) {
        if let Some(call) = self.calls.lock().expect("界面调用表锁中毒").get_mut(id) {
            call.done = true;
            call.result = Some(result);
        }
    }

    fn fail(&self, id: &str, kind: String, message: String) {
        if let Some(call) = self.calls.lock().expect("界面调用表锁中毒").get_mut(id) {
            call.done = true;
            call.error = Some((kind, message));
        }
    }

    /// 复用的主人会话；服务器拒了令牌（设备被删）就清掉，下次重登。
    pub(crate) async fn owner_login(
        &self,
        matrix: &crate::matrix::Matrix,
        owner: &str,
    ) -> Result<crate::matrix::Login, crate::matrix::MatrixError> {
        let mut guard = self.owner_session.lock().await;
        if let Some(login) = guard.as_ref() {
            return Ok(login.clone());
        }
        let login = matrix.login(owner, APP_SENDER_DEVICE).await?;
        *guard = Some(login.clone());
        Ok(login)
    }

    pub(crate) async fn drop_owner_session(&self, stale: &crate::matrix::Login) {
        let mut guard = self.owner_session.lock().await;
        if guard.as_ref() == Some(stale) {
            *guard = None;
        }
    }

    /// 取一次结果：没完成时返回 `None`，完成时连着调用一起删掉。
    fn take(&self, id: &str) -> Option<Value> {
        let mut calls = self.calls.lock().expect("界面调用表锁中毒");
        if !calls.get(id)?.done {
            return None;
        }
        let call = calls.remove(id)?;
        Some(match call.error {
            Some((kind, message)) => {
                json!({"done": true, "error": {"kind": kind, "message": message}})
            }
            None => json!({"done": true, "result": call.result}),
        })
    }
}

#[derive(Deserialize)]
pub(crate) struct CallRequest {
    pin: String,
    tool: String,
    #[serde(default)]
    arguments: serde_json::Map<String, Value>,
}

pub(crate) async fn call(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Json(body): Json<CallRequest>,
) -> Response {
    if let Some(response) = unauthorized(&gateway, peer, &headers) {
        return response;
    }
    let (_, plugin, _, _, _) = match resource_pin(&gateway, &body.pin) {
        Ok(found) => found,
        Err(response) => return response,
    };
    let Some(mcp) = &gateway.mcp else {
        return failed(
            &gateway,
            StatusCode::SERVICE_UNAVAILABLE,
            "核心没有接上总线",
        );
    };
    let id = crate::secret::random_token();
    gateway.app_calls.start(&id);
    let bus = mcp.bus.clone();
    let calls = gateway.app_calls.clone();
    let task_id = id.clone();
    let tool = body.tool;
    let arguments = body.arguments;
    tokio::spawn(async move {
        match bus.app_call(&plugin, &tool, arguments).await {
            Ok(result) => match serde_json::to_value(result) {
                Ok(value) => calls.finish(&task_id, value),
                Err(e) => calls.fail(&task_id, "internal".to_owned(), e.to_string()),
            },
            Err(failure) => calls.fail(&task_id, failure.kind.to_owned(), failure.message),
        }
    });
    Json(json!({"id": id})).into_response()
}

pub(crate) async fn result(
    State(gateway): State<Arc<Gateway>>,
    peer: Option<Extension<TunnelPeer>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    if let Some(response) = unauthorized(&gateway, peer, &headers) {
        return response;
    }
    match gateway.app_calls.take(&id) {
        Some(value) => Json(value).into_response(),
        None if gateway
            .app_calls
            .calls
            .lock()
            .expect("界面调用表锁中毒")
            .contains_key(&id) =>
        {
            Json(json!({"done": false})).into_response()
        }
        None => error_response(StatusCode::NOT_FOUND, "not_found", "没有这个调用"),
    }
}
