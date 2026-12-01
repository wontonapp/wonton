//! 推送：App 被杀或锁屏时，新消息经推送唤醒 App 并弹出系统通知（ADR-0003 的“设计：加密推送”）。
//!
//! 推送地址和设备的推送公钥来自平台（Android 上是 UnifiedPush 分发器），壳用
//! [`PushAction::SetPushEndpoint`](crate::PushAction::SetPushEndpoint) 交给核心。核心把它经隧道登记给家里的服务器，再在
//! Matrix 上注册指向家里推送代理的 pusher，进展在 [`ChatViewModel::push`](crate::ChatViewModel::push) 里。推送内容
//! 按 Web Push 的标准加密（RFC 8291），推送服务和中继只看到密文。壳收到推送、在本机解开后交给客户端核心的
//! `resolve_push`：核心经隧道取回消息、在本机解密，给出要显示的 [`PushNotification`]。

use serde::{Deserialize, Serialize};

use crate::{ChatFailure, MessageSummary, SecretString};

mod budget;
mod category;
mod payload;
#[cfg(test)]
mod tests;

pub use budget::{MAX_BODY_CHARS, MAX_PLAINTEXT_BYTES};

/// 平台给的推送地址，即 Web Push 的推送订阅（W3C Push API 的 `PushSubscription`，RFC 8030、RFC 8291）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PushEndpoint {
    /// 推送地址：家里的服务器把加密后的推送 POST 到这里（RFC 8030 的推送资源）。
    pub url: String,
    /// 本设备收推送用的 P-256 公钥：未压缩的点（65 字节），base64url（RFC 8291 的 `p256dh`）。
    pub p256dh: String,
    /// 认证密钥（16 字节），base64url（RFC 8291 的 `auth`）。只交给家里的服务器：知道它和推送地址就能伪造推送。
    pub auth: SecretString,
}

/// 这台设备怎么收新消息（ADR-0003）。存在本机，换设备要重新选。只有 Android 的壳显示这个选项：iOS 只有系统推送。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum PushMethod {
    /// 前台服务让进程和隧道在后台一直连着，同步到的新消息由 App 自己弹通知（[`ChatViewModel::background_notifications`](crate::ChatViewModel::background_notifications)）。
    #[default]
    Keepalive,
    /// 经 UnifiedPush 分发器收推送（[`PushAction::SetPushEndpoint`](crate::PushAction::SetPushEndpoint)），App 被杀也能收到。
    UnifiedPush,
}

/// 推送的状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PushStatus {
    /// 壳还没给推送地址。
    NoEndpoint,
    /// 平台收不了推送：没有装分发器，分发器拒绝了登记或者注销了本 App。
    Unavailable { message: String },
    /// 正在登记给家里的服务器、在 Matrix 上注册 pusher。
    Registering,
    /// 已登记：App 被杀或锁屏时，新消息也会弹出通知。
    Registered,
    /// 登记失败。回到前台、隧道重新连上时重试；`Unauthorized` 要主人重新配对。
    Failed {
        reason: ChatFailure,
        message: String,
    },
}

/// 一条推送对应的通知，壳照着弹出系统通知。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PushNotification {
    /// 消息来自哪台服务器（[`ServerRow::id`](crate::ServerRow::id)）。点开通知时先切到这台再进房间。推送来自一台
    /// 已经从手机上移除的服务器时为空，内容是 [`PushContent::Unavailable`]。
    pub server_id: Option<String>,
    /// 消息所在的房间，点开通知时进入它。同一个房间的通知用它合并，卡片除外：答完要单独撤掉。
    pub room_id: String,
    pub event_id: String,
    /// 发送者的显示名，没有时是用户 ID。推送里两样都没带时为空，壳写一句“不知道是谁发的”。
    pub sender: Option<String>,
    /// 房间名；私聊时为空，标题用发送者。
    pub room_name: Option<String>,
    pub content: PushContent,
    pub category: NotificationCategory,
    /// 这条消息是确认卡片时才有。
    pub confirmation: Option<PushConfirmation>,
    /// 这条通知是新的联系人请求时才有；这时不对应房间里的消息，`room_id`、`event_id` 为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub contact_request: Option<crate::ContactRequestPush>,
    /// 消息发在旁聊里时是旁聊根的事件 ID（ADR-0093 §4）：点通知进那个旁聊，不是主对话。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub thread_root: Option<String>,
    /// App 锁着（ADR-0102）：壳不显示发送者和正文，只写一句有新消息。
    #[serde(default)]
    pub hidden: bool,
    /// 锁屏上是否隐藏这条通知的内容（ADR-0101 §5，主人在设置里按类别关的）。壳据此设系统的可见性；
    /// 系统自己的“显示预览”设成隐藏时它优先。
    #[serde(default)]
    pub lock_screen_private: bool,
    /// 所有房间未读消息的总数（邀请按 1 计），壳写到启动器角标上。已经读到最新时为 0。
    #[serde(default)]
    pub unread_total: u32,
}

/// 通知的类别。Android 每个类别一个通知渠道，主人在系统设置里分别开关；iOS 当作通知的分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum NotificationCategory {
    /// 聊天消息。
    Message,
    /// 等主人回答的确认卡片：Agent 停在那里等，默认比消息更醒目。新的联系人请求也用这个类别（“等你确认”）。
    Confirmation,
    /// 插件通知（ADR-0047）的 `warning`、`critical` 级别，以及应用邮件（ADR-0056）。
    PluginNotice,
}

/// 通知对应的确认卡片：每张卡片一条通知，壳按它撤下答完和过期的。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PushConfirmation {
    /// 卡片 ID。
    pub id: String,
    /// 过期的时刻，Unix 毫秒。
    pub expires_at_ms: u64,
    /// 卡片显示在哪个会话：点开通知进这个房间。为空时（核心自己发起的卡片）打开“等你确认”列表。确认卡片的通知
    /// 不对应房间里的消息，[`PushNotification::room_id`] 是这里的房间（没有时为空），`event_id` 是卡片 ID。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "uniffi", uniffi(default = None))]
    pub origin: Option<crate::ConfirmationOrigin>,
    /// 通知上能直接点的按钮（ADR-0101 §1）：和卡片上是同一组，最多 3 个。要填密钥或设置的卡片为空，
    /// 点通知进 App 填。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "uniffi", uniffi(default = []))]
    pub choices: Vec<crate::CardChoice>,
}

/// 通知的正文。核心只给类别和原文，通知上的文字（图片、文件的占位，邀请，取不到时的说明）由壳按系统语言写。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PushContent {
    /// 取回了消息并在本机解密。`Undecryptable` 不会出现在这里，那是 [`PushContent::Unavailable`]。
    Message { summary: MessageSummary },
    /// 有人邀请主人加入这个房间。
    Invite,
    /// 取不到正文（隧道连不上、还没收到房间密钥等），照实说明，不显示成正常的消息。`message` 是给日志和“详情”
    /// 的原因，通知上的文字由壳按 `reason` 写。
    Unavailable {
        reason: ChatFailure,
        message: String,
    },
}

/// 消息类型（ADR-0118）。附件消息的正文是文件名、类型放在 `msgtype` 里，不带 URL 和缩略图；不认识的落 `Other`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
#[serde(rename_all = "snake_case")]
pub enum PushMessageType {
    Text,
    Image,
    Audio,
    Video,
    File,
    /// 通话邀请、通话通知（`m.call.*`）。
    Call,
    /// 有人邀请主人加入房间（`m.room.member` 的 `invite`，没有正文）。
    Invite,
    Other,
}

/// 发给设备的推送明文（加密前）。字段名是和 App 之间的契约（ADR-0003 的“接口：推送”，ADR-0118 加正文）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevicePayload {
    /// 发推送的这台服务器的 endpoint ID（配对码里的那个）：手机配了多台服务器，靠它知道该连哪台去取消息。
    pub server: String,
    pub room_id: String,
    pub event_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender_display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prio: Option<String>,
    /// 正文；附件消息是文件名，最长 [`MAX_BODY_CHARS`] 个字符，换行合并成空格。加密房间、邀请和只有计数的通知没有。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub msgtype: Option<PushMessageType>,
    /// 正文被截掉了：手机先显示这段，点开后再取全。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub truncated: bool,
    /// 消息在旁聊里时的话题根（ADR-0093）：通知点开进那个旁聊，预览也只补在那个旁聊里。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_root: Option<String>,
    /// 新的联系人请求（ADR-0045）：不对应房间里的消息，`room_id`、`event_id` 为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_request: Option<crate::ContactRequestPush>,
}
