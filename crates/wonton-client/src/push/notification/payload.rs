//! 推送解开后的明文：字段、解析，以及由它直接给出的通知（联系人请求、取不到正文的占位、推送自带正文）。

use serde::Deserialize;
use wonton_l10n::l10n;
use wonton_protocol::{
    ChatFailure, ContactRequestPush, CoreError, DeviceConfirmationPush, NotificationCategory,
    PushContent, PushNotification,
};

use crate::l10n::{CATALOG, language};

/// 推送解开后的明文，字段同核心的 `DevicePayload`（核心有契约测试锁住字段名）。确认卡片的推送（ADR-0016）
/// 不是房间里的消息：只有 `server` 和 `confirmation` 两段，凭卡片 ID 经单张接口取卡片。
#[derive(Clone, Deserialize)]
pub(crate) struct Payload {
    /// 发推送的服务器的 endpoint ID。
    pub(crate) server: String,
    #[serde(default)]
    pub(super) room_id: Option<String>,
    #[serde(default)]
    pub(super) event_id: Option<String>,
    pub(super) sender: Option<String>,
    pub(super) sender_display_name: Option<String>,
    pub(super) room_name: Option<String>,
    /// 推送里带的正文（ADR-0118）：不加密房间的消息整条或开头一段；附件位置是文件名。
    #[serde(default)]
    body: Option<String>,
    /// 消息类型，如 `m.text`、`m.image`；附件靠它写类型。
    #[serde(default)]
    msgtype: Option<String>,
    /// 正文放不下被截断了：通知上标出来，点开房间后取全。
    #[serde(default)]
    truncated: bool,
    /// 这条消息在旁聊里时的话题根（ADR-0093）。
    #[serde(default)]
    pub(super) thread_root: Option<String>,
    /// 新的联系人请求（ADR-0045）：不对应房间里的消息，`room_id`、`event_id` 为空。
    #[serde(default)]
    pub(super) contact_request: Option<ContactRequestPush>,
    #[serde(default)]
    pub(super) confirmation: Option<DeviceConfirmationPush>,
}

impl Payload {
    /// 不是家里推送代理发的格式时返回 `InvalidInput`。
    pub(crate) fn parse(payload: &[u8]) -> Result<Self, CoreError> {
        serde_json::from_slice(payload).map_err(|e| {
            invalid(&l10n!(
                CATALOG,
                language(),
                "push-payload-invalid",
                reason = e.to_string()
            ))
        })
    }

    /// 联系人请求的通知：推送里带齐了要显示的原值，不用取消息。类别同确认卡片（“等你确认”），正文的位置放
    /// `Invite`：壳看到 `contact_request` 按它写文字。
    pub(super) fn contact_request(&self) -> Option<PushNotification> {
        let request = self.contact_request.clone()?;
        Some(PushNotification {
            server_id: None,
            room_id: String::new(),
            event_id: String::new(),
            sender: request
                .display_name
                .clone()
                .or_else(|| Some(request.user_id.clone())),
            room_name: None,
            content: PushContent::Invite,
            category: NotificationCategory::Confirmation,
            confirmation: None,
            contact_request: Some(request),
            thread_root: None,
            hidden: false,
            lock_screen_private: false,
            unread_total: 0,
        })
    }

    /// 取不到正文时的通知：只有推送里带的发送者和房间，原因照实写。
    pub(crate) fn unavailable(&self, reason: ChatFailure, message: String) -> PushNotification {
        PushNotification {
            // 槽位由 `ClientCore` 填：推送这一层不知道自己属于哪个槽位。
            server_id: None,
            room_id: self.room_id.clone().unwrap_or_default(),
            event_id: self.event_id.clone().unwrap_or_default(),
            sender: self
                .sender_display_name
                .clone()
                .or_else(|| self.sender.clone()),
            room_name: self.room_name.clone(),
            content: PushContent::Unavailable { reason, message },
            category: NotificationCategory::Message,
            confirmation: None,
            contact_request: None,
            thread_root: None,
            hidden: false,
            lock_screen_private: false,
            unread_total: 0,
        }
    }

    /// 推送里带了正文时通知上写什么：附件写类型和文件名，截断的带省略号。没带正文（比如文件名丢了）
    /// 返回空，走取消息那条路。
    ///
    /// 类型认两种写法：核心的推送明文里是 `PushMessageType` 的小写（`image`），Matrix 的 `content.msgtype`
    /// 是带前缀的 `m.image`；去掉 `m.` 之后按同一个词比。
    pub(super) fn body_text(&self) -> Option<String> {
        let body = self
            .body
            .as_deref()
            .map(str::trim)
            .filter(|body| !body.is_empty())?;
        let msgtype = self
            .msgtype
            .as_deref()
            .map(|t| t.strip_prefix("m.").unwrap_or(t));
        let mut text = match msgtype {
            Some("image") => l10n!(CATALOG, language(), "push-preview-image", filename = body),
            Some("file") | Some("audio") | Some("video") => {
                l10n!(CATALOG, language(), "push-preview-file", filename = body)
            }
            _ => body.to_owned(),
        };
        if self.truncated {
            text.push('…');
        }
        Some(text)
    }
}

pub(super) fn invalid(reason: &str) -> CoreError {
    CoreError::InvalidInput {
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
#[path = "payload_tests.rs"]
mod payload_tests;
