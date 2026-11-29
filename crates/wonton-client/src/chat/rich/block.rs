use pulldown_cmark::{Event, Tag, TagEnd};
use wonton_protocol::{RichBlock, RichBlockKind, RichLink, RichSpan};

use super::super::links::LinkTargets;
use super::delimiters::without_zero_width;

#[derive(Default)]
pub(super) struct Builder {
    pub(super) blocks: Vec<RichBlock>,
    pub(super) spans: Vec<RichSpan>,
    pub(super) bold: u32,
    pub(super) italic: u32,
    pub(super) strike: u32,
    pub(super) links: Vec<Option<RichLink>>,
    /// 每层列表下一项的序号，无序列表为 `None`。
    pub(super) lists: Vec<Option<u64>>,
    /// 当前列表项的符号，还没画出去。
    pub(super) marker: Option<String>,
    pub(super) quotes: u32,
    pub(super) heading: bool,
    pub(super) code: Option<String>,
    pub(super) table: Option<Table>,
    /// 图片开始时的片段数，用来发现图片没有替代文字。
    pub(super) image_start: usize,
}

#[derive(Default)]
pub(super) struct Table {
    rows: Vec<Vec<String>>,
    row: Vec<String>,
    pub(super) cell: String,
}

impl Builder {
    pub(super) fn event(&mut self, event: Event<'_>, links: &LinkTargets) {
        match event {
            Event::Start(tag) => self.start(tag, links),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&without_zero_width(&text), links),
            Event::Code(text) => self.inline_code(&without_zero_width(&text)),
            // HTML 不解释，原样显示。
            Event::Html(text) | Event::InlineHtml(text) => {
                self.span(without_zero_width(&text).trim_end(), None);
            }
            Event::SoftBreak | Event::HardBreak => self.span("\n", None),
            Event::Rule => {
                self.flush();
                self.push(RichBlockKind::Rule, Vec::new());
            }
            Event::TaskListMarker(done) => {
                self.marker = Some(if done { "☑" } else { "☐" }.to_owned());
            }
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>, links: &LinkTargets) {
        match tag {
            Tag::Heading { .. } => self.heading = true,
            Tag::BlockQuote(_) => {
                self.flush();
                self.quotes += 1;
            }
            Tag::CodeBlock(_) => {
                self.flush();
                self.code = Some(String::new());
            }
            Tag::List(start) => {
                self.flush();
                self.lists.push(start);
            }
            Tag::Item => self.marker = Some(self.next_marker()),
            Tag::Table(_) => {
                self.flush();
                self.table = Some(Table::default());
            }
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { dest_url, .. } => self
                .links
                .push(links.explicit(&without_zero_width(&dest_url))),
            Tag::Image { dest_url, .. } => {
                self.links
                    .push(links.explicit(&without_zero_width(&dest_url)));
                self.image_start = self.spans.len();
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Item | TagEnd::HtmlBlock => self.flush(),
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = false;
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes -= 1;
            }
            TagEnd::CodeBlock => {
                let code = self.code.take().unwrap_or_default();
                self.push_code(code.trim_end_matches('\n'));
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::TableCell => {
                if let Some(table) = &mut self.table {
                    let cell = std::mem::take(&mut table.cell);
                    table.row.push(cell);
                }
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                if let Some(table) = &mut self.table {
                    let row = std::mem::take(&mut table.row);
                    table.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.push(RichBlockKind::Table { rows: table.rows }, Vec::new());
                }
            }
            TagEnd::Emphasis => self.italic -= 1,
            TagEnd::Strong => self.bold -= 1,
            TagEnd::Strikethrough => self.strike -= 1,
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => self.end_image(),
            _ => {}
        }
    }

    fn next_marker(&mut self) -> String {
        match self.lists.last_mut() {
            Some(Some(next)) => {
                let marker = format!("{next}.");
                *next += 1;
                marker
            }
            _ => "•".to_owned(),
        }
    }

    /// 结束当前的文字。列表项没有文字时符号也要画，项里可能只有代码块。
    pub(super) fn flush(&mut self) {
        if self.spans.is_empty() && self.marker.is_none() {
            return;
        }
        let kind = match self.marker.take() {
            Some(marker) => RichBlockKind::ListItem { marker },
            None if self.heading => RichBlockKind::Heading,
            None => RichBlockKind::Paragraph,
        };
        let spans = std::mem::take(&mut self.spans);
        self.push(kind, spans);
    }

    fn push_code(&mut self, text: &str) {
        let spans = vec![RichSpan {
            text: text.to_owned(),
            ..RichSpan::default()
        }];
        self.push(RichBlockKind::Code, spans);
    }

    fn push(&mut self, kind: RichBlockKind, spans: Vec<RichSpan>) {
        // 列表项自己在外层列表的缩进里，项里的其他内容对齐到项的文字下面。
        let depth = match kind {
            RichBlockKind::ListItem { .. } => self.lists.len().saturating_sub(1),
            _ => self.lists.len(),
        };
        self.blocks.push(RichBlock {
            kind,
            depth: u32::try_from(depth).unwrap_or(u32::MAX),
            quoted: self.quotes > 0,
            spans,
        });
    }
}
