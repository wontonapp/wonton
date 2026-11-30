use hyper::HeaderMap;
use serde::Serialize;
use serde_json::Value;
use wonton_protocol::{ConfirmationOrigin, ORIGIN_ROOM_HEADER, ORIGIN_THREAD_HEADER};

use super::super::{Bus, Caller};
use crate::matrix::BotAccount;

/// Matrix 的房间 ID、事件 ID 最长 255 字节（Matrix 规范的标识符上限），再长的不是合法标识。
const MAX_ID: usize = 255;

/// 这次调用报的来源会话：`_meta` 的 `app.wonton/origin` 为准，没有或者写错了再看请求头。没报、报的不像 Matrix 标识时是
/// `None`。
pub(in crate::mcp) fn reported_origin(
    meta: Option<&Value>,
    headers: Option<&HeaderMap>,
) -> Option<ConfirmationOrigin> {
    let from_meta = meta
        .and_then(|value| serde_json::from_value::<ConfirmationOrigin>(value.clone()).ok())
        .and_then(checked);
    from_meta.or_else(|| {
        let headers = headers?;
        let text = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        checked(ConfirmationOrigin {
            room_id: text(ORIGIN_ROOM_HEADER)?.to_owned(),
            thread_id: text(ORIGIN_THREAD_HEADER).map(str::to_owned),
        })
    })
}

/// 房间 ID 以 `!` 开头；话题的根事件以 `$` 开头，不像的话题丢掉、房间照用。
pub(in crate::mcp) fn checked(origin: ConfirmationOrigin) -> Option<ConfirmationOrigin> {
    let like = |id: &str, sigil: char| id.len() > 1 && id.len() <= MAX_ID && id.starts_with(sigil);
    if !like(&origin.room_id, '!') {
        return None;
    }
    Some(ConfirmationOrigin {
        thread_id: origin.thread_id.filter(|thread| like(thread, '$')),
        room_id: origin.room_id,
    })
}

/// 报的来源没用上时审计里的一行（ADR-0016：审计里记下报的和用的）。
#[derive(Serialize)]
struct OriginRecord<'a> {
    caller: &'a str,
    event: &'static str,
    reported: &'a ConfirmationOrigin,
    used: Option<&'a ConfirmationOrigin>,
    reason: &'a str,
}

impl Bus {
    pub(super) async fn checked_origin(
        &self,
        caller: &Caller,
        account: &BotAccount,
        shares_home: bool,
        recipient: Option<&str>,
    ) -> Option<ConfirmationOrigin> {
        let home = shares_home.then(|| ConfirmationOrigin {
            room_id: account.home_room.clone(),
            thread_id: None,
        });
        // 没报来源：落到主房间，不算没用上，审计不记。
        let Some(reported) = caller.origin.as_ref() else {
            return home;
        };
        let checked = if shares_home && reported.room_id == account.home_room {
            Ok(())
        } else {
            self.both_joined(&account.user_id, recipient, &reported.room_id)
                .await
        };
        match checked {
            Ok(()) => Some(reported.clone()),
            Err(reason) => {
                tracing::warn!(caller = %caller.id, room = %reported.room_id, %reason, "报的来源会话没用上，卡片落到 Bot 的主房间");
                self.audit.record(&OriginRecord {
                    caller: caller.id.as_str(),
                    event: "confirmation_origin_rejected",
                    reported,
                    used: home.as_ref(),
                    reason: &reason,
                });
                home
            }
        }
    }

    /// 以 Bot 的身份查房间成员：Bot 和收件人都已加入才算。核心临时代 Bot 登录一台设备，查完退出。
    async fn both_joined(
        &self,
        bot_user: &str,
        recipient: Option<&str>,
        room: &str,
    ) -> Result<(), String> {
        let cards = self.cards()?;
        let matrix = cards
            .matrix
            .clone()
            .ok_or_else(|| "service_unavailable: the core has no Matrix connection".to_owned())?;
        let localpart = bot_user
            .strip_prefix('@')
            .and_then(|rest| rest.split_once(':'))
            .map(|(localpart, _)| localpart)
            .ok_or_else(|| format!("invalid_input: {bot_user} is not a Matrix user ID"))?;
        let person = matrix.user_id(recipient.unwrap_or(&cards.owner));
        let login = matrix
            .login(localpart, "Wonton 核心（核对来源会话）")
            .await
            .map_err(|e| format!("service_unavailable: {e}"))?;
        let session = matrix.session(&login);
        let members = session.joined_members(room).await;
        if let Err(error) = session.logout().await {
            tracing::warn!(bot = %bot_user, %error, "核对来源会话后没能退出临时设备");
        }
        let members = members.map_err(|e| format!("not_a_member: {e}"))?;
        if members.iter().any(|m| m == bot_user) && members.contains(&person) {
            Ok(())
        } else {
            Err("not_shared: the bot and the recipient are not both in this room".to_owned())
        }
    }
}

/// Matrix 用户 ID（`@localpart:服务器名`）里的用户名；不是这个写法返回 `None`，让查角色时按认不出处理。
pub(in crate::mcp) fn localpart(user_id: &str) -> Option<&str> {
    let rest = user_id.strip_prefix('@')?;
    let (localpart, server) = rest.split_once(':')?;
    (!localpart.is_empty() && !server.is_empty()).then_some(localpart)
}

#[cfg(test)]
mod tests {
    use hyper::header::HeaderValue;
    use serde_json::json;

    use super::*;

    fn headers(room: &str, thread: Option<&str>) -> HeaderMap {
        let mut map = HeaderMap::new();
        map.insert(ORIGIN_ROOM_HEADER, HeaderValue::from_str(room).unwrap());
        if let Some(thread) = thread {
            map.insert(ORIGIN_THREAD_HEADER, HeaderValue::from_str(thread).unwrap());
        }
        map
    }

    #[test]
    fn meta_wins_over_headers() {
        let meta = json!({"room_id": "!meta:s", "thread_id": "$t"});
        let origin = reported_origin(Some(&meta), Some(&headers("!header:s", None))).unwrap();
        assert_eq!(origin.room_id, "!meta:s");
        assert_eq!(origin.thread_id.as_deref(), Some("$t"));
    }

    #[test]
    fn headers_are_used_when_meta_is_missing_or_malformed() {
        let from = |meta: Option<Value>| {
            reported_origin(meta.as_ref(), Some(&headers("!h:s", Some("$root"))))
        };
        assert_eq!(from(None).unwrap().room_id, "!h:s");
        assert_eq!(from(Some(json!({"room": "!x:s"}))).unwrap().room_id, "!h:s");
        assert_eq!(from(Some(json!({"room_id": "x"}))).unwrap().room_id, "!h:s");
        assert_eq!(from(None).unwrap().thread_id.as_deref(), Some("$root"));
    }

    #[test]
    fn ids_that_are_not_matrix_ids_are_dropped() {
        assert_eq!(reported_origin(None, Some(&headers("general", None))), None);
        let bad_thread = json!({"room_id": "!r:s", "thread_id": "root"});
        let origin = reported_origin(Some(&bad_thread), None).unwrap();
        assert_eq!((origin.room_id.as_str(), origin.thread_id), ("!r:s", None));
        let long = json!({"room_id": format!("!{}", "a".repeat(MAX_ID))});
        assert_eq!(reported_origin(Some(&long), None), None);
        assert_eq!(reported_origin(None, None), None);
    }
}
