//! 超了频率：这条丢弃并回 429；第一次超限还在私聊里告诉主人，到什么时候能恢复。

use std::time::Duration;

use axum::response::Response;
use hyper::StatusCode;
use serde_json::json;
use wonton_protocol::PluginNotice;

use crate::gateway::Gateway;
use crate::gateway::api::error_response;
use crate::gateway::notify_limit::{Denied, PER_DAY, PER_MINUTE};
use crate::matrix::NoticeRoom;
use crate::plugin::languages::Languages;

/// 超了频率：这条丢弃并返回 429；第一次超限还在私聊里告诉主人，到什么时候恢复。
pub(super) async fn drop_and_tell(
    gateway: &Gateway,
    notices: &NoticeRoom,
    notice: &PluginNotice,
    denied: Denied,
) -> Response {
    let wait = wait_text(denied.retry_after);
    tell_limit(
        notices,
        &notice.plugin_name,
        &denied,
        &gateway.plugins.owner_languages(),
    )
    .await;
    error_response(
        StatusCode::TOO_MANY_REQUESTS,
        "rate_limited",
        &format!(
            "通知发得太频繁（每分钟 {} 条、每天 {} 条），约 {}后再试",
            PER_MINUTE, PER_DAY, wait
        ),
    )
}

pub(crate) async fn tell_limit(
    notices: &NoticeRoom,
    plugin_name: &str,
    denied: &Denied,
    languages: &Languages,
) {
    if let Some(body) = limit_hint(plugin_name, denied, languages)
        && let Err(error) = notices
            .send(&json!({"msgtype": "m.notice", "body": body}))
            .await
    {
        tracing::error!(%error, %plugin_name, "发通知的超限提示失败");
    }
}

pub(crate) fn limit_hint(
    plugin_name: &str,
    denied: &Denied,
    languages: &Languages,
) -> Option<String> {
    denied.first.then(|| {
        crate::l10n::text(
            languages,
            "chat-notify-rate-limited",
            &[
                ("plugin", plugin_name.into()),
                (
                    "seconds",
                    denied
                        .retry_after
                        .as_secs()
                        .max(1)
                        .to_string()
                        .as_str()
                        .into(),
                ),
            ],
        )
    })
}

/// 多久以后能再发，说人话：向上取整，不到一分钟是秒，不到一小时是分钟，更长是小时。
fn wait_text(wait: Duration) -> String {
    let secs = wait.as_secs();
    if secs < 60 {
        format!("{secs} 秒")
    } else if secs < 3600 {
        format!("{} 分钟", secs.div_ceil(60))
    } else {
        format!("{} 小时", secs.div_ceil(3600))
    }
}
