//! 从正文里摘出文件链接，连同包着它的 markdown 一起去掉。

use super::*;

#[test]
fn links_are_removed_from_the_body_with_their_markdown() {
    let link = link();
    let cases = [
        (link.clone(), ""),
        (format!("照片：{link}"), "照片："),
        (format!("{link}就是它"), "就是它"),
        (format!("照片是{link}，请查收。"), "照片是，请查收。"),
        (format!("给你 {link}."), "给你 ."),
        (format!("给你 {link} 了"), "给你 了"),
        (format!("{link} 给你"), "给你"),
        (format!("给你 [照片.jpg]({link}) 了"), "给你 了"),
        (format!("给你 ![照片]({link})"), "给你"),
        (format!("[照片]({link} \"七月\")"), ""),
        (format!("[{link}]({link})"), ""),
        (format!("<{link}>"), ""),
        (format!("`{link}`"), ""),
        (format!("**{link}**"), ""),
        (format!("（{link}）"), "（）"),
        (format!("第一段\n\n{link}\n\n第二段"), "第一段\n\n第二段"),
        (format!("第一行\n{link}\n第二行"), "第一行\n第二行"),
        (format!("上一行\n  缩进 {link}"), "上一行\n  缩进"),
    ];
    for (text, body) in cases {
        let found = extract_file_links(&text);
        assert_eq!(found.body, body, "{text}");
        assert_eq!(found.files, vec![id()], "{text}");
    }
}

#[test]
fn several_links_keep_their_order_without_duplicates() {
    let (first, second) = (id().link(), other_id().link());
    let found = extract_file_links(&format!(
        "两个文件：\n- {second}\n- [a]({first})\n1. {second}\n\n看看"
    ));
    assert_eq!(found.body, "两个文件：\n\n看看");
    assert_eq!(found.files, vec![other_id(), id()]);

    let found = extract_file_links(&format!("{first} {second}"));
    assert_eq!(found.body, "");
    assert_eq!(found.files, vec![id(), other_id()]);
}

/// 不够严格时，别的 URL 或者模型改过的链接会被当成文件，从正文里吞掉。
#[test]
fn text_that_is_not_exactly_a_link_is_left_alone() {
    let short = &ID[..25];
    for text in [
        format!("wonton://file/{short}"),
        format!("wonton://file/{ID}a"),
        format!("wonton://file/{ID}/"),
        format!("wonton://file/{ID}/thumbnail"),
        format!("wonton://file/{ID}.jpg"),
        format!("wonton://file/{ID}?name=a"),
        format!("wonton://file/{ID}#a"),
        format!("WONTON://file/{ID}"),
        format!("wonton://FILE/{ID}"),
        format!("wonton://file/{}", ID.to_uppercase()),
        format!("xwonton://file/{ID}"),
        format!("https://example.com/wonton://file/{ID}"),
        format!("https://example.com/?u=wonton://file/{ID}"),
        "wonton://file/".to_owned(),
        "wonton://file/编号编号编号编号编号编号编号编号编".to_owned(),
        "wonton://pair?code=abc  多个  空格\n\n\n还有空行 ".to_owned(),
    ] {
        let found = extract_file_links(&text);
        assert_eq!(found.body, text);
        assert_eq!(found.files, vec![]);
    }
}
