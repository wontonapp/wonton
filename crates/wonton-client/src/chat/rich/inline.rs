use wonton_protocol::{RichLink, RichSpan};

use super::super::links::{self, LinkTargets};
use super::block::Builder;

impl Builder {
    pub(super) fn text(&mut self, text: &str, links: &LinkTargets) {
        if let Some(code) = &mut self.code {
            code.push_str(text);
        } else if self.table.is_some() || self.active_link().is_some() {
            self.span(text, None);
        } else {
            // 号码先切出来：linkify 会把 `+1.555.010.7000` 的点分号码当成 IPv4 地址，号码得压过它。
            let mut at = 0;
            for phone in links::phones(text) {
                self.links_in(&text[at..phone.start], links);
                self.dial(&text[phone.clone()], links);
                at = phone.end;
            }
            self.links_in(&text[at..], links);
        }
    }

    pub(super) fn inline_code(&mut self, text: &str) {
        if let Some(table) = &mut self.table {
            table.cell.push_str(text);
            return;
        }
        let span = RichSpan {
            text: text.to_owned(),
            code: true,
            ..self.style(None)
        };
        self.add(span);
    }

    pub(super) fn span(&mut self, text: &str, link: Option<RichLink>) {
        if text.is_empty() {
            return;
        }
        if let Some(table) = &mut self.table {
            table.cell.push_str(&text.replace('\n', " "));
            return;
        }
        let span = RichSpan {
            text: text.to_owned(),
            ..self.style(link)
        };
        self.add(span);
    }

    fn style(&self, link: Option<RichLink>) -> RichSpan {
        RichSpan {
            bold: self.bold > 0,
            italic: self.italic > 0,
            strike: self.strike > 0,
            link: link.or_else(|| self.active_link().cloned()),
            ..RichSpan::default()
        }
    }

    /// 样式相同的接上去：解析器会把一段文字切成好几个事件。
    fn add(&mut self, span: RichSpan) {
        if let Some(last) = self.spans.last_mut() {
            let same = RichSpan {
                text: last.text.clone(),
                ..span.clone()
            };
            if same == *last {
                last.text.push_str(&span.text);
                return;
            }
        }
        self.spans.push(span);
    }
}
