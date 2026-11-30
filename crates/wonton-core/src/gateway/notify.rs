//! `notify.wonton.internal`：插件把通知交给核心，核心以核心账号发进主人的"Wonton"私聊（ADR-0047）。按来源地址认出
//! 插件（同 `mcp.wonton.internal`），只放行申请了 `notify` 的插件；频率超了的丢弃，并在第一次超限时告诉主人。
//!
//! 除了自己那套 `{title, body, level, path}`，还收上游常见的写法：ntfy 的纯文本正文配 `Title`、`Priority`、`Tags`
//! 头，Gotify 的 `{title, message, priority}`。其余 JSON 拍平成可读文本；没有标题时从载荷里取，不再要求必填。
//! 插件把上游应用的通知地址直接填成 `WONTON_NOTIFY_URL` 就能用，路径不看（ntfy 的主题、Gotify 的 `/message`）。
//!
//! 门面：对外只留入口和超限提示，按职责分在下面的模块里——鉴权与发送、读请求体、载荷解析、文字处理、
//! 合成通知、超限回复。

mod body;
mod compose;
mod entry;
mod limit;
mod payload;
mod text;

pub use entry::request;
#[allow(unused_imports)] // `tell_limit` 暂时没有别的调用方，路径照旧保留
pub(crate) use limit::{limit_hint, tell_limit};
