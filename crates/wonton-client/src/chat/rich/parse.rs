use pulldown_cmark::{Options, Parser};
use wonton_protocol::RichBlock;

use super::super::links::LinkTargets;
use super::block::Builder;
use super::delimiters::relax_delimiters;

/// 自己发的：只有一段，链接可以点。
pub(crate) fn plain(text: &str, links: &LinkTargets) -> Vec<RichBlock> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut builder = Builder::default();
    builder.text(text, links);
    builder.flush();
    builder.blocks
}

pub(crate) fn markdown(text: &str, links: &LinkTargets) -> Vec<RichBlock> {
    let options =
        Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
    let mut builder = Builder::default();
    let relaxed = relax_delimiters(text);
    for event in Parser::new_ext(&relaxed, options) {
        builder.event(event, links);
    }
    // 只有链接引用定义这类内容时解析不出东西，消息不能因此消失。
    if builder.blocks.is_empty() {
        return plain(text, links);
    }
    builder.blocks
}
