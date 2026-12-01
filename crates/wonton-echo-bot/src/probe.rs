//! `echo-bot probe`：冒烟测试里扮演主人的一台设备。
//!
//! ```text
//! echo-bot probe --homeserver <地址> [--proxy <代理>] --login-token <JWT> --room <房间> --bot <Bot 的用户 ID>
//!                [--text <文字>]… [--reply echo|any] [--match <文字>] [--wait <秒>] [--settle <秒>]
//!                [--thread <话题根事件 ID|auto>] [--thread-delay <秒>] [--print-event-id <任意值>] [--mention <用户 ID>]
//!                [--redacted <秒>] [--token-only <任意值>] [--store <目录>] [--device-id <设备 ID>]
//! ```
//!
//! 用核心签的登录令牌登录一台临时设备（密钥只在内存里；给了 `--store` 就存下来，同一台设备接着用），
//! 按顺序发每条 `--text`，每发一条等 Bot 回一条：`--reply echo`（默认）要求回 `回声：<原文>`，`--reply any`
//! 只要回了文字就行（如 Hermes 这种模型驱动的 Bot）。回复的加密状态要和房间一致（加密房间里的必须加密，
//! 不加密房间里的必须是明文）。`--settle` 时收到回复后接着收，直到 Bot 这么多秒不再说话：Bot 先说一句再去
//! 调要等主人确认的工具时，这样才收得到它最后的回答。结束时退出登录，设备一起删掉；给了 `--store` 时不退出，
//! 设备留着给下次用。
//!
//! 参数解析在 `options`，恢复或新建登录、收尾退出在 `session`，收发的主循环在 `converse`，
//! 每一轮的发送、撤回核对和等回复在 `rounds`；这里只留跨模块的类型和 `run` 的 re-export。

mod converse;
mod options;
mod rounds;
mod session;

pub use session::run;

use std::time::Duration;

use matrix_sdk::ruma::{OwnedRoomId, OwnedUserId};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reply {
    /// 回 `回声：<原文>`。
    Echo,
    /// 回了文字就行。
    Any,
}

struct Options {
    homeserver: String,
    proxy: Option<String>,
    token: String,
    room: OwnedRoomId,
    bot: OwnedUserId,
    texts: Vec<String>,
    reply: Reply,
    /// 只认含这段文字的回复（`--reply any` 时用来跳过 m.notice 之类的插话）。
    match_text: Option<String>,
    wait: Duration,
    settle: Option<Duration>,
    /// 把消息都发进这个根消息开的话题，也只收这个话题里 Bot 的回复；`auto` 是第一条消息自己
    /// 当根、后面的进它开的话题（同一台设备，免去第二台设备现建密钥）。
    thread: Option<String>,
    /// `auto` 时第一条发出后等多久再发第一条话题消息。
    thread_delay: Duration,
    /// 每发一条消息后打印它的事件 ID，供调用方在服务器上核对（如撤回）。
    print_event_id: bool,
    /// 每条消息都带上这个提及；群里的命令要提及 Bot 才算数。
    mention: Option<OwnedUserId>,
    /// 发完消息等服务器把它撤回（content 清空），最多等这么多秒。
    redacted: Option<Duration>,
    /// 只登录并打印访问令牌，不进房间。
    token_only: bool,
    /// 复用这个设备 ID 登录：同一步里重试沿用同一台设备，对方已经认得的设备不用重新发现。
    device_id: Option<String>,
    /// 把加密库和登录状态都存在这个目录里：同一台设备跨次可用，不再每次新建（对方的设备表里一直是它）。
    /// 给了就不退出登录，设备留着。
    store: Option<String>,
}

/// Bot 发来的文字（`m.text` 或 `m.notice`）：正文和是不是加密消息。
type Message = (String, bool);
