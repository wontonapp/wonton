//! 把消息文字排成壳直接画的块和片段：别人发的（多半是 Bot）按 Markdown 解析，自己发的原样显示。
//!
//! 为了消息里的内容不能让 App 做额外的事：HTML 原样显示成文字，图片不去下载，只画成链接。链接的认法、补全和类别见
//! [`super::links`]；核心自己的 `wonton://` 通知链接（ADR-0041）交给系统。

mod block;
mod delimiters;
mod inline;
mod link;
mod parse;
mod render;
#[cfg(test)]
mod tests;

pub(super) use link::CJK_PUNCTUATION;
pub(crate) use parse::{markdown, plain};
pub(crate) use render::{copy_text, flatten};
