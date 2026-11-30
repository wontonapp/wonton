use linkify::{LinkFinder, LinkKind};
use wonton_protocol::RichLinkKind;

use super::super::rich::CJK_PUNCTUATION;
use super::phones::phones;
use super::{ExternalLink, LinkTargets};

/// 扫描顺序和 `rich` 排版一样：号码先切出来，`linkify` 认网址和邮箱，中文标点隔开的段各自判断。
pub(crate) fn first_external_link(text: &str, links: &LinkTargets) -> Option<ExternalLink> {
    let mut at = 0;
    for phone in phones(text) {
        if let Some(link) = external_in(&text[at..phone.start], links) {
            return Some(link);
        }
        at = phone.end;
    }
    external_in(&text[at..], links)
}

fn external_in(text: &str, links: &LinkTargets) -> Option<ExternalLink> {
    let mut finder = LinkFinder::new();
    finder.kinds(&[LinkKind::Url, LinkKind::Email]);
    finder.url_must_have_scheme(false);
    for part in finder.spans(text) {
        if part.kind().is_none() {
            continue;
        }
        let mut rest = part.as_str();
        while !rest.is_empty() {
            let cut = rest.find(CJK_PUNCTUATION).unwrap_or(rest.len());
            let (piece, tail) = rest.split_at(cut);
            if let Some(link) = piece_link(piece, links) {
                return Some(link);
            }
            // 标点是 `char`，切过去要按它自己的 UTF-8 字节长度，字符数 1 对多字节标点是半个字符。
            let punctuation = tail.chars().next().map_or(0, char::len_utf8);
            rest = &tail[punctuation..];
        }
    }
    None
}

/// 一段切开的文字：是外部链接就返回。
fn piece_link(piece: &str, links: &LinkTargets) -> Option<ExternalLink> {
    if piece.is_empty() {
        return None;
    }
    let kind = if piece.contains('@') && !piece.contains("://") {
        LinkKind::Email
    } else {
        LinkKind::Url
    };
    let link = links.link(piece, &kind)?;
    (link.kind == RichLinkKind::External).then(|| ExternalLink {
        raw: piece.to_owned(),
        url: link.url,
    })
}
