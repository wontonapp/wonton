use wonton_protocol::{RichBlock, RichBlockKind};

/// 列表预览和通知用的文字，去掉了排版，换行还在：这两处各自决定显示几行。
pub(crate) fn flatten(blocks: &[RichBlock]) -> String {
    let texts = blocks.iter().map(|block| match &block.kind {
        RichBlockKind::Table { rows } => {
            rows.iter().flatten().cloned().collect::<Vec<_>>().join(" ")
        }
        _ => block.spans.iter().map(|span| span.text.as_str()).collect(),
    });
    texts
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 复制出去的文字：看到什么复制什么，不带 Markdown 的符号。
pub(crate) fn copy_text(blocks: &[RichBlock]) -> String {
    let lines: Vec<String> = blocks
        .iter()
        .filter_map(|block| {
            let text: String = block.spans.iter().map(|span| span.text.as_str()).collect();
            match &block.kind {
                RichBlockKind::ListItem { marker } => Some(format!("{marker} {text}")),
                RichBlockKind::Table { rows } => Some(
                    rows.iter()
                        .map(|row| row.join("\t"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                RichBlockKind::Rule => None,
                _ => Some(text),
            }
        })
        .collect();
    lines.join("\n")
}
