//! 一条消息带上文字和文件链接时的正文拼装。

use super::*;

/// 契约：一次发送里的文件合成一条消息（ADR-0094 第 2 节），收到的一方拆回原来的字和文件。
#[test]
fn a_files_message_carries_the_text_then_one_link_per_line() {
    let body = files_message_body("  这是上个月的账单\n", &[id(), other_id()]);
    assert_eq!(
        body,
        format!("这是上个月的账单\n\n{}\n{}", id().link(), other_id().link())
    );
    let found = extract_file_links(&body);
    assert_eq!(found.body.trim_end(), "这是上个月的账单");
    assert_eq!(found.files, vec![id(), other_id()]);

    assert_eq!(files_message_body(" ", &[id()]), id().link());
    assert_eq!(files_message_body("只有字", &[]), "只有字");
}
