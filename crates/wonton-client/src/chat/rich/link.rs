use linkify::{LinkFinder, LinkKind};
use wonton_protocol::RichLink;

use super::super::links::LinkTargets;
use super::block::Builder;

/// linkify 只认 ASCII 标点是网址的结尾，中文句子里紧跟网址的标点会被算进地址。
pub(crate) const CJK_PUNCTUATION: [char; 15] = [
    '。', '，', '、', '；', '：', '！', '？', '）', '】', '》', '」', '』', '”', '’', '…',
];

impl Builder {
    /// 图片画成链接，文字是替代文字；没有替代文字时显示地址，不让消息里的内容凭空消失。
    pub(super) fn end_image(&mut self) {
        let link = self.links.pop().flatten();
        if self.image_start == self.spans.len()
            && let Some(link) = link
        {
            self.span(&link.url.clone(), Some(link));
        }
    }

    /// 一段没有号码的文字里的网址和邮箱。
    pub(super) fn links_in(&mut self, text: &str, links: &LinkTargets) {
        let mut finder = LinkFinder::new();
        finder.kinds(&[LinkKind::Url, LinkKind::Email]);
        finder.url_must_have_scheme(false);
        for part in finder.spans(text) {
            match part.kind() {
                None => self.span(part.as_str(), None),
                Some(_) => self.link(part.as_str(), links),
            }
        }
    }

    /// 一段号码：`tel:` 明写的和裸写的都交给 `tel:` 的解析。
    pub(super) fn dial(&mut self, number: &str, links: &LinkTargets) {
        match links.link(number, &LinkKind::Url) {
            Some(link) => self.span(number, Some(link)),
            None => self.span(number, None),
        }
    }

    /// 一个链接片段。`linkify` 会把中文标点隔开的几个地址连成一段，先按标点切开，每一段各自判断。
    fn link(&mut self, found: &str, links: &LinkTargets) {
        let mut rest = found;
        while !rest.is_empty() {
            let cut = rest.find(CJK_PUNCTUATION).unwrap_or(rest.len());
            let (part, tail) = rest.split_at(cut);
            self.piece(part, links);
            let punctuation: String = tail.chars().take(1).collect();
            self.span(&punctuation, None);
            rest = &tail[punctuation.len()..];
        }
    }

    /// 切开的一段：可能是地址、邮箱，也可能只是紧跟着网址的汉字。
    fn piece(&mut self, part: &str, links: &LinkTargets) {
        if part.is_empty() {
            return;
        }
        // 按这一段自己的样子认，不沿用整段的类别。
        let kind = if part.contains('@') && !part.contains("://") {
            LinkKind::Email
        } else {
            LinkKind::Url
        };
        match links.link(part, &kind) {
            Some(link) => self.span(part, Some(link)),
            None => self.span(part, None),
        }
    }

    pub(super) fn active_link(&self) -> Option<&RichLink> {
        self.links.iter().rev().find_map(Option::as_ref)
    }
}
