use super::super::links::{self, LinkTargets};
use super::*;
use wonton_protocol::{MatrixTarget, RichBlock, RichLinkKind};

fn md(text: &str) -> Vec<RichBlock> {
    markdown(text, &LinkTargets::default())
}

fn pl(text: &str) -> Vec<RichBlock> {
    plain(text, &LinkTargets::default())
}

fn links(blocks: &[RichBlock]) -> Vec<&str> {
    blocks
        .iter()
        .flat_map(|block| &block.spans)
        .filter_map(|span| span.link.as_ref())
        .map(|link| link.url.as_str())
        .collect()
}

#[test]
fn copied_text_is_what_the_reader_sees() {
    let blocks = md("**重点** 和 `code`\n\n- 第一项\n- [链接](https://example.com)");
    assert_eq!(copy_text(&blocks), "重点 和 code\n• 第一项\n• 链接");
}

#[test]
fn bot_text_loses_its_markup() {
    let blocks = md("The launch passphrase in `rehearsal-notes.txt` is **`lantern-42`**.");
    assert_eq!(
        flatten(&blocks),
        "The launch passphrase in rehearsal-notes.txt is lantern-42."
    );
    let spans = &blocks[0].spans;
    assert!(spans[1].code && !spans[1].bold);
    assert!(spans[3].code && spans[3].bold);
}

fn bold_parts(text: &str) -> (String, Vec<String>) {
    let blocks = md(text);
    let bold = blocks[0]
        .spans
        .iter()
        .filter(|span| span.bold)
        .map(|span| span.text.clone())
        .collect();
    (flatten(&blocks), bold)
}

#[test]
fn bold_works_next_to_chinese_punctuation() {
    assert_eq!(
        bold_parts("这是**“重点”**吧，这是**普通粗体**吧"),
        (
            "这是“重点”吧，这是普通粗体吧".to_owned(),
            vec!["“重点”".to_owned(), "普通粗体".to_owned()]
        )
    );
    assert_eq!(
        bold_parts("**注意：**后面的内容"),
        ("注意：后面的内容".to_owned(), vec!["注意：".to_owned()])
    );
}

#[test]
fn delimiters_stay_literal_where_nothing_was_meant() {
    assert_eq!(flatten(&md("2*(3+4)*5")), "2*(3+4)*5");
    assert_eq!(flatten(&md("`a**“b”**c`")), "a**“b”**c");
}

#[test]
fn own_text_stays_as_typed() {
    let blocks = pl("**不是粗体** `也不是代码`");
    assert_eq!(flatten(&blocks), "**不是粗体** `也不是代码`");
    assert_eq!(blocks[0].spans.len(), 1);
}

#[test]
fn only_web_mail_and_app_links_can_be_opened() {
    let blocks = md(
        "[a](javascript:alert(1)) [b](file:///etc/passwd) [c](https://example.com) \
         [d](mailto:a@example.com) [e](wonton://settings/peers) https://example.org/x。 \
         ![f](http://example.com/i.png)",
    );
    assert_eq!(
        links(&blocks),
        [
            "https://example.com/",
            "mailto:a@example.com",
            "wonton://settings/peers",
            "https://example.org/x",
            "http://example.com/i.png",
        ]
    );
}

fn kinds(blocks: &[RichBlock]) -> Vec<(String, String, RichLinkKind)> {
    blocks
        .iter()
        .flat_map(|block| &block.spans)
        .filter_map(|span| {
            let link = span.link.as_ref()?;
            Some((span.text.clone(), link.url.clone(), link.kind.clone()))
        })
        .collect()
}

/// 行为：正文里不带协议的网址、邮箱、插件页、matrix.to、号码和 App 链接都成了链接，类别由核心给。
#[test]
fn links_are_found_and_classified() {
    let targets = links::test_targets(&[("app.grafana", "http://app-grafana.home.example:18480/")]);
    let blocks = markdown(
        "看 example.com/a，写给 test@example.com；插件 http://app-grafana.home.example:18480/explore，\
         用户 https://matrix.to/#/@family:home.example，事件 https://matrix.to/#/!abc:home.example/$e，\
         电话 +86 138 0013 8000，App wonton://settings/peers。",
        &targets,
    );
    assert_eq!(
        kinds(&blocks),
        [
            (
                "example.com/a".to_owned(),
                "http://example.com/a".to_owned(),
                RichLinkKind::External
            ),
            (
                "test@example.com".to_owned(),
                "mailto:test@example.com".to_owned(),
                RichLinkKind::Email
            ),
            (
                "http://app-grafana.home.example:18480/explore".to_owned(),
                "http://app-grafana.home.example:18480/explore".to_owned(),
                RichLinkKind::Plugin {
                    plugin_id: "app.grafana".to_owned()
                }
            ),
            (
                "https://matrix.to/#/@family:home.example".to_owned(),
                "https://matrix.to/#/@family:home.example".to_owned(),
                RichLinkKind::Matrix {
                    target: MatrixTarget::User {
                        user_id: "@family:home.example".to_owned()
                    }
                }
            ),
            (
                "https://matrix.to/#/!abc:home.example/$e".to_owned(),
                "https://matrix.to/#/!abc:home.example/$e".to_owned(),
                RichLinkKind::Matrix {
                    target: MatrixTarget::Room {
                        room_id: "!abc:home.example".to_owned(),
                        event_id: Some("$e".to_owned())
                    }
                }
            ),
            (
                "+86 138 0013 8000".to_owned(),
                "tel:+8613800138000".to_owned(),
                RichLinkKind::Phone
            ),
            (
                "wonton://settings/peers".to_owned(),
                "wonton://settings/peers".to_owned(),
                RichLinkKind::Other
            ),
        ]
    );
    // 切掉的中文标点留在文字里，不掉字。
    assert_eq!(
        flatten(&blocks),
        "看 example.com/a，写给 test@example.com；插件 http://app-grafana.home.example:18480/explore，\
         用户 https://matrix.to/#/@family:home.example，事件 https://matrix.to/#/!abc:home.example/$e，\
         电话 +86 138 0013 8000，App wonton://settings/peers。"
    );
}

/// 只认真的顶级域：文件名（`main.rs`）和不在公共后缀表里的写法不是链接。
#[test]
fn file_names_are_not_links() {
    let none = md("改了 main.rs、README.md 和 config.yaml，用 Vue.js");
    assert_eq!(kinds(&none), []);
    // 有路径、端口或者 `www.` 就是网址。
    let some = md("看 example.com/a 和 x.io、example.cn，还有 example.md/x 和 example.md:8080");
    assert_eq!(
        kinds(&some)
            .iter()
            .map(|(_, _, kind)| kind.clone())
            .collect::<Vec<_>>(),
        [
            RichLinkKind::External,
            RichLinkKind::External,
            RichLinkKind::External,
            RichLinkKind::External,
            RichLinkKind::External,
        ]
    );
}

/// 认不出的不猜：单字母顶级域、版本号、算式里的加号都不是链接。
#[test]
fn short_hosts_and_formulas_stay_plain() {
    let blocks = md("a.b 里 v1.2.3，C++17 和 1+2，tel:+1234567");
    assert_eq!(
        kinds(&blocks),
        [(
            "tel:+1234567".to_owned(),
            "tel:+1234567".to_owned(),
            RichLinkKind::Phone
        )]
    );
    // 点分组的号码和 `tel:` 明写的点分号码都是电话，不是 IPv4 网页。
    let dotted = md("打 +1.555.010.7000 或 tel:+1.555.010.7000");
    assert_eq!(
        kinds(&dotted),
        [
            (
                "+1.555.010.7000".to_owned(),
                "tel:+15550107000".to_owned(),
                RichLinkKind::Phone
            ),
            (
                "tel:+1.555.010.7000".to_owned(),
                "tel:+15550107000".to_owned(),
                RichLinkKind::Phone
            ),
        ]
    );
    assert_eq!(
        flatten(&blocks),
        "a.b 里 v1.2.3，C++17 和 1+2，tel:+1234567"
    );
}

/// 同一个插件站点上的地址只有装了那个插件才算插件页，别的都是外部网页。
#[test]
fn plugin_pages_need_the_plugin() {
    let none = md("http://app-grafana.home.example:18480/explore");
    assert_eq!(kinds(&none)[0].2, RichLinkKind::External);
    let blocked = markdown(
        "[插件](http://app-grafana.home.example:18480/)",
        &links::test_targets(&[("app.grafana", "http://app-grafana.home.example:18480/")]),
    );
    assert_eq!(
        kinds(&blocked)[0].2,
        RichLinkKind::Plugin {
            plugin_id: "app.grafana".to_owned()
        }
    );
}

/// Markdown 目标要是相对路径就不是网址，文字还在；带协议的照常是链接。
#[test]
fn relative_markdown_targets_are_not_links() {
    let blocks = md("见 [说明](main.rs) 和 [文档](docs/a.md)，站 [example](https://example.com)");
    assert_eq!(links(&blocks), ["https://example.com/"]);
    assert_eq!(flatten(&blocks), "见 说明 和 文档，站 example");
}

/// 裸写的 App 链接也是链接：核心的提醒里直接贴 `wonton://…`。
#[test]
fn a_bare_app_link_is_a_link() {
    let blocks = md("其他服务器 wonton://settings/peers 看看");
    assert_eq!(links(&blocks), ["wonton://settings/peers"]);
}

#[test]
fn html_is_shown_not_interpreted() {
    let blocks = md("前 <img src=x onerror=y> 后\n\n<script>alert(1)</script>");
    assert_eq!(
        flatten(&blocks),
        "前 <img src=x onerror=y> 后\n<script>alert(1)</script>"
    );
}

#[test]
fn tables_have_a_preview_too() {
    assert_eq!(flatten(&md("| a | b |\n| - | - |\n| c | d |")), "a b c d");
}

#[test]
fn nothing_parsed_still_shows_the_message() {
    assert_eq!(
        flatten(&md("[a]: https://example.com")),
        "[a]: https://example.com"
    );
}
