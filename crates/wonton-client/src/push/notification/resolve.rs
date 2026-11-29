//! 推送的解析流程：等会话、等家里的连接、按推送内容给出通知，最后统一补上锁屏和未读。
//! 确认卡片不是房间里的消息，凭卡片 ID 经隧道取卡片（ADR-0016）。

use std::sync::Arc;
use std::time::{Duration, Instant};

use url::Url;
use wonton_l10n::l10n;
use wonton_matrix::{MatrixSession, OwnedEventId, OwnedRoomId};
use wonton_protocol::{
    ChatAccount, ChatFailure, ConfirmationState, CoreError, DeviceConfirmationPush, HomeStatus,
    MessageSummary, NotificationCategory, ProxySettings, PushConfirmation, PushContent,
    PushNotification,
};

use super::super::PushLink;
use super::super::preview::{Preview, now_ms};
use super::payload::{Payload, invalid};
use super::summary::push_notification;
use crate::chat::{failure, fetch_card, unread_total};
use crate::l10n::{CATALOG, language};

/// 等 Matrix 会话就绪最多这么久：推送唤醒的进程要先建好本地代理、从本机恢复会话。
const SESSION_WAIT: Duration = Duration::from_secs(12);

/// 取消息最多等这么久。matrix-sdk 的通知客户端有自己的超时（缺房间密钥时最多再等几秒），这里兜底，隧道卡住时
/// 也能在系统给的后台时间里给出结果。
const FETCH_WAIT: Duration = Duration::from_secs(15);

/// 等家里的连接就绪最多这么久：确认卡片的推送要经隧道取卡片（ADR-0016），和 [`SESSION_WAIT`] 一个道理。
const HOME_WAIT: Duration = Duration::from_secs(12);

impl PushLink {
    /// 推送里带了正文的通知（ADR-0118）：内容直接来自推送，顺带记进本机时间线的预览。
    fn body_notification(
        &self,
        payload: &Payload,
        room_id: &OwnedRoomId,
        event_id: &OwnedEventId,
        text: String,
    ) -> PushNotification {
        self.previews.remember(Preview {
            room_id: room_id.to_string(),
            event_id: event_id.to_string(),
            sender: payload.sender.clone(),
            sender_name: payload.sender_display_name.clone(),
            room_name: payload.room_name.clone(),
            body: text.clone(),
            thread_root: payload.thread_root.clone(),
            timestamp_ms: now_ms(),
        });
        PushNotification {
            server_id: None,
            room_id: room_id.to_string(),
            event_id: event_id.to_string(),
            sender: payload
                .sender_display_name
                .clone()
                .or_else(|| payload.sender.clone()),
            room_name: payload.room_name.clone(),
            content: PushContent::Message {
                summary: MessageSummary::Text { text },
            },
            category: NotificationCategory::Message,
            confirmation: None,
            contact_request: None,
            thread_root: payload.thread_root.clone(),
            hidden: false,
            lock_screen_private: false,
            unread_total: 0,
        }
    }

    /// 不用显示（按推送规则不该响、消息已撤回）时返回 `None`。返回前按设置补上锁屏是否隐藏和未读总数。
    pub(crate) async fn resolve(
        &self,
        payload: &Payload,
    ) -> Result<Option<PushNotification>, CoreError> {
        let resolved = self.resolve_inner(payload).await?;
        Ok(resolved.map(|notification| self.decorate(notification)))
    }

    /// 锁屏是否隐藏按类别的设置（ADR-0101 §5），未读总数照房间列表算（§3）。每一路通知都经过这里，
    /// 各处构造时不用各填一遍、也不会漏。
    pub(crate) fn decorate(&self, mut notification: PushNotification) -> PushNotification {
        notification.lock_screen_private = self.lock_screen.borrow().hidden(notification.category);
        notification.unread_total = unread_total(&self.chat.view());
        notification
    }

    async fn resolve_inner(
        &self,
        payload: &Payload,
    ) -> Result<Option<PushNotification>, CoreError> {
        if let Some(notification) = payload.contact_request() {
            return Ok(Some(notification));
        }
        if let Some(confirmation) = &payload.confirmation {
            return Ok(self.resolve_confirmation(confirmation).await);
        }
        let started = Instant::now();
        let room_id = payload
            .room_id
            .as_deref()
            .ok_or_else(|| {
                invalid(&l10n!(
                    CATALOG,
                    language(),
                    "push-payload-invalid",
                    reason = "no room_id"
                ))
            })?
            .parse::<OwnedRoomId>()
            .map_err(|e| {
                invalid(&l10n!(
                    CATALOG,
                    language(),
                    "push-invalid-room-id",
                    reason = e.to_string()
                ))
            })?;
        let event_id = payload
            .event_id
            .as_deref()
            .ok_or_else(|| {
                invalid(&l10n!(
                    CATALOG,
                    language(),
                    "push-payload-invalid",
                    reason = "no event_id"
                ))
            })?
            .parse::<OwnedEventId>()
            .map_err(|e| {
                invalid(&l10n!(
                    CATALOG,
                    language(),
                    "push-invalid-event-id",
                    reason = e.to_string()
                ))
            })?;
        // 推送里带了正文（ADR-0118）：直接弹通知、写进本机时间线，不连家里。点开房间时预览就在，服务器的
        // 同一条消息同步到以后换成真正的事件。
        if let Some(text) = payload.body_text() {
            return Ok(Some(
                self.body_notification(payload, &room_id, &event_id, text),
            ));
        }
        let unavailable = |reason, message| payload.unavailable(reason, message);
        let session = match self.wait_session().await {
            Ok(session) => session,
            Err((reason, message)) => {
                tracing::info!(elapsed = ?started.elapsed(), %message, "push: the session isn't ready");
                return Ok(Some(unavailable(reason, message)));
            }
        };
        let session_ready = started.elapsed();
        let fetched =
            tokio::time::timeout(FETCH_WAIT, session.notification(&room_id, &event_id)).await;
        tracing::info!(?session_ready, elapsed = ?started.elapsed(), "push: finished fetching the message");
        let message = match fetched {
            Err(_) => {
                let message = l10n!(
                    CATALOG,
                    language(),
                    "push-fetch-timeout",
                    seconds = FETCH_WAIT.as_secs()
                );
                return Ok(Some(unavailable(
                    ChatFailure::TransportUnavailable,
                    message,
                )));
            }
            Ok(Err(error)) => {
                let message = l10n!(
                    CATALOG,
                    language(),
                    "push-fetch-failed",
                    reason = error.to_string()
                );
                return Ok(Some(unavailable(failure(&error), message)));
            }
            Ok(Ok(None)) => return Ok(None),
            Ok(Ok(Some(message))) => message,
        };
        Ok(push_notification(
            None,
            session.user_id(),
            &room_id,
            &event_id,
            message,
        ))
    }

    /// 等聊天登录（或从本机恢复）好。登录失败、超时都给出原因；正在重连的等到超时。
    pub(in crate::push) async fn wait_session(
        &self,
    ) -> Result<Arc<MatrixSession>, (ChatFailure, String)> {
        let mut chat = self.chat.subscribe();
        let waiting = async {
            loop {
                if let Ok(session) = self.chat.current() {
                    return Ok(session);
                }
                if let ChatAccount::Failed { reason, message } = &chat.borrow_and_update().account {
                    return Err((*reason, message.clone()));
                }
                if chat.changed().await.is_err() {
                    return Err((
                        ChatFailure::Upstream,
                        l10n!(CATALOG, language(), "push-core-closed"),
                    ));
                }
            }
        };
        match tokio::time::timeout(SESSION_WAIT, waiting).await {
            Ok(result) => result,
            Err(_) => Err(match (self.chat.view().account, self.home.view().status) {
                (_, HomeStatus::NotConfigured) => (
                    ChatFailure::NotReady,
                    l10n!(CATALOG, language(), "push-not-paired"),
                ),
                (_, HomeStatus::Disconnected { message, .. }) => (
                    ChatFailure::TransportUnavailable,
                    l10n!(
                        CATALOG,
                        language(),
                        "push-home-unreachable",
                        reason = message
                    ),
                ),
                // 正在重连的接着等，等不到就报上一次登录失败的原因。
                (ChatAccount::Reconnecting { reason, message }, _) => (reason, message),
                (_, HomeStatus::Connecting | HomeStatus::Connected) => (
                    ChatFailure::TransportUnavailable,
                    l10n!(
                        CATALOG,
                        language(),
                        "push-session-timeout",
                        seconds = SESSION_WAIT.as_secs()
                    ),
                ),
            }),
        }
    }

    /// 确认卡片的推送（ADR-0016）：凭卡片 ID 经隧道取一张卡片。还在等回答的弹通知，点开进来源会话或
    /// “等你确认”列表；已经结束的不弹（设备从列表知道）；取不到的照实说取不到，用推送里带的标题。
    async fn resolve_confirmation(
        &self,
        confirmation: &DeviceConfirmationPush,
    ) -> Option<PushNotification> {
        let unavailable = |reason: ChatFailure| PushNotification {
            server_id: None,
            // 卡片不是房间里的消息：没有房间和事件，点开去哪儿由 `confirmation.origin` 决定。
            room_id: String::new(),
            event_id: String::new(),
            sender: None,
            room_name: None,
            content: PushContent::Unavailable {
                reason,
                message: confirmation.title.clone(),
            },
            category: NotificationCategory::Confirmation,
            confirmation: None,
            contact_request: None,
            thread_root: None,
            hidden: false,
            lock_screen_private: false,
            unread_total: 0,
        };
        let Some((core_url, proxy)) = self.wait_home().await else {
            tracing::info!("push: the home connection isn't ready for a confirmation");
            return Some(unavailable(ChatFailure::TransportUnavailable));
        };
        match fetch_card(core_url, proxy, &confirmation.id).await {
            // 核心说没有这张卡片：它早就结束被移出了，或者核心重启过把它忘了。不用再提醒。
            Ok(None) => None,
            Ok(Some(card)) if card.state == ConfirmationState::Pending => {
                let origin = card.origin.clone();
                // 卡片来自旁聊的，点通知直接进那个旁聊（ADR-0093 §5）。
                let thread_root = origin.as_ref().and_then(|origin| origin.thread_id.clone());
                Some(PushNotification {
                    server_id: None,
                    // 有来源会话的进那个房间，没有的（核心自己发起的）进“等你确认”列表。
                    room_id: origin
                        .as_ref()
                        .map(|origin| origin.room_id.clone())
                        .unwrap_or_default(),
                    event_id: card.id.clone(),
                    sender: None,
                    room_name: None,
                    content: PushContent::Message {
                        summary: MessageSummary::Text {
                            text: card.title.clone(),
                        },
                    },
                    category: NotificationCategory::Confirmation,
                    confirmation: Some(PushConfirmation {
                        id: card.id,
                        expires_at_ms: card.expires_at_ms,
                        origin,
                        // 表单塞不进通知：要密钥、要设置的卡片点开进 App 填（ADR-0101 §1）。
                        choices: if card.secret_inputs.is_empty() && card.settings.is_none() {
                            card.choices.into_iter().take(3).collect()
                        } else {
                            Vec::new()
                        },
                    }),
                    contact_request: None,
                    thread_root,
                    hidden: false,
                    lock_screen_private: false,
                    unread_total: 0,
                })
            }
            // 已经结束的：不弹。
            Ok(Some(_)) => None,
            Err(problem) => Some(unavailable(problem.reason)),
        }
    }

    /// 等家里的连接就绪最多这么久：推送唤醒的进程要先建好隧道、拿到核心的地址。等不到就照实说取不到。
    async fn wait_home(&self) -> Option<(Url, ProxySettings)> {
        let mut home = self.home.subscribe();
        let waiting = async {
            loop {
                let proxy = home.borrow_and_update().proxy.clone();
                if let Some(proxy) = proxy
                    && let Some(core_url) = self.home.core_url()
                {
                    return Some((core_url, proxy));
                }
                if home.changed().await.is_err() {
                    return None;
                }
            }
        };
        tokio::time::timeout(HOME_WAIT, waiting)
            .await
            .unwrap_or(None)
    }
}
