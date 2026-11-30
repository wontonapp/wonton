use std::ops::Range;

use linkify::LinkKind;
use wonton_protocol::{MatrixTarget, RichLinkKind};

use super::*;

fn kind(targets: &LinkTargets, found: &str, kind: LinkKind) -> RichLinkKind {
    targets.link(found, &kind).unwrap().kind
}

#[test]
fn plugin_pages_are_recognized_by_origin_and_path() {
    let targets = test_targets(&[
        ("app.grafana", "http://app-grafana.home.example:18480/"),
        ("app.notes", "https://notes.example/home/"),
    ]);
    assert_eq!(
        kind(
            &targets,
            "http://app-grafana.home.example:18480/explore",
            LinkKind::Url
        ),
        RichLinkKind::Plugin {
            plugin_id: "app.grafana".into()
        }
    );
    assert_eq!(
        kind(&targets, "https://notes.example/home/deep", LinkKind::Url),
        RichLinkKind::Plugin {
            plugin_id: "app.notes".into()
        }
    );
    // 同一个站点别的路径、别的端口都是外部网页。
    assert_eq!(
        kind(&targets, "https://notes.example/other", LinkKind::Url),
        RichLinkKind::External
    );
    assert_eq!(
        kind(
            &targets,
            "http://app-grafana.home.example:9999/",
            LinkKind::Url
        ),
        RichLinkKind::External
    );
}

#[test]
fn matrix_links_carry_a_user_or_room() {
    let targets = LinkTargets::default();
    assert_eq!(
        kind(
            &targets,
            "https://matrix.to/#/@family:home.example",
            LinkKind::Url
        ),
        RichLinkKind::Matrix {
            target: MatrixTarget::User {
                user_id: "@family:home.example".into()
            }
        }
    );
    assert_eq!(
        kind(
            &targets,
            "https://matrix.to/#/%23room:home.example/$event",
            LinkKind::Url
        ),
        RichLinkKind::Matrix {
            target: MatrixTarget::Room {
                room_id: "#room:home.example".into(),
                event_id: Some("$event".into())
            }
        }
    );
    // 没有片段的 matrix.to 是客户端选择页。
    assert_eq!(
        kind(&targets, "https://matrix.to/", LinkKind::Url),
        RichLinkKind::External
    );
    assert_eq!(
        kind(&targets, "https://matrix.to/#/not-a-link", LinkKind::Url),
        RichLinkKind::External
    );
}
#[test]
fn matrix_routing_parameters_do_not_change_the_target() {
    let targets = LinkTargets::default();
    for (url, event_id) in [
        (
            "https://matrix.to/#/%23room:example.com?via=example.com",
            None,
        ),
        (
            "https://matrix.to/#/%23room:example.com/%24event?via=example.com",
            Some("$event".to_owned()),
        ),
    ] {
        assert_eq!(
            kind(&targets, url, LinkKind::Url),
            RichLinkKind::Matrix {
                target: MatrixTarget::Room {
                    room_id: "#room:example.com".into(),
                    event_id
                },
            }
        );
    }
}

/// 显式写的 Markdown 目标要带协议：相对路径（`main.rs`、`docs/a.md`）不是网址。
#[test]
fn explicit_targets_need_a_scheme() {
    let targets = LinkTargets::default();
    assert!(targets.explicit("main.rs").is_none());
    assert!(targets.explicit("docs/a.md").is_none());
    assert_eq!(
        targets.explicit("https://example.com/x").unwrap().url,
        "https://example.com/x"
    );
    assert_eq!(
        targets.explicit("mailto:a@example.com").unwrap().kind,
        RichLinkKind::Email
    );
}

/// 家里服务器自己的域名不带协议也是链接，插件地址照样认成插件页。
#[test]
fn local_server_names_are_links() {
    let targets = test_targets(&[("app.grafana", "http://app-grafana.home.localhost:18480/")]);
    let link = targets
        .link("app-grafana.home.localhost:18480/explore", &LinkKind::Url)
        .unwrap();
    assert_eq!(
        link.kind,
        RichLinkKind::Plugin {
            plugin_id: "app.grafana".into()
        }
    );
    assert_eq!(
        targets
            .link("wonton.localhost", &LinkKind::Url)
            .unwrap()
            .kind,
        RichLinkKind::External
    );
}

#[test]
fn bare_domains_need_a_real_top_level_domain() {
    let targets = LinkTargets::default();
    assert!(targets.link("main.rs", &LinkKind::Url).is_none());
    assert!(targets.link("config.yaml", &LinkKind::Url).is_none());
    assert!(targets.link("a.b", &LinkKind::Url).is_none());
    assert!(targets.link("example.notatld", &LinkKind::Url).is_none());
    for link in ["x.io", "example.cn", "example.md/x", "example.md:8080"] {
        let link = targets.link(link, &LinkKind::Url).unwrap();
        assert_eq!(link.kind, RichLinkKind::External, "{link:?}");
    }
}

#[test]
fn phones_need_a_country_code_and_whole_digits() {
    assert_eq!(phones("打 +86 138-0013-8000，谢谢"), vec![4..21]);
    assert_eq!(phones("电话+8613800138000，谢谢"), vec![6..20]);
    assert_eq!(phones("C++17 和 1+2"), Vec::<Range<usize>>::new());
    assert_eq!(phones("+1234567"), Vec::<Range<usize>>::new());
    assert_eq!(phones("a+8613800138000"), Vec::<Range<usize>>::new());
    // `tel:` 前缀算进同一个区间，里面的 `+` 不另算一次。
    assert_eq!(phones("打 tel:+86 138 0013 8000"), vec![4..25]);
}

#[test]
fn tel_numbers_are_canonicalized() {
    let targets = LinkTargets::default();
    let link = targets
        .link("tel:+86 (138) 0013-8000", &LinkKind::Url)
        .unwrap();
    assert_eq!(link.url, "tel:+8613800138000");
    assert_eq!(link.kind, RichLinkKind::Phone);
}

/// 中文标点紧挨着链接：标点不算进链接，前面带标点也不影响认出来。
#[test]
fn cjk_punctuation_around_a_link_is_not_part_of_it() {
    let targets = LinkTargets::default();
    for punctuation in ['；', '，', '。', '、', '！', '？', '：'] {
        let text = format!("记下：https://example.com/a{punctuation}回头见");
        let link = first_external_link(&text, &targets).unwrap();
        assert_eq!(link.raw, "https://example.com/a", "{text}");
        assert_eq!(link.url, "https://example.com/a", "{text}");
    }
}

/// 标点前那段不是外部链接（文件名、matrix.to）时，跳过标点继续找，不 panic。
#[test]
fn punctuation_after_a_non_external_piece_keeps_the_search_going() {
    let targets = LinkTargets::default();
    for punctuation in ['；', '，', '。', '、', '！', '？', '：'] {
        let text = format!("先看 main.rs{punctuation}再开 https://example.com/a");
        let link = first_external_link(&text, &targets).unwrap();
        assert_eq!(link.raw, "https://example.com/a", "{text}");
    }
    // matrix.to 不是外部链接，同一个 span 里后面的外部链接照样认出来。
    let glued = "https://matrix.to/#/@a:b；https://example.com/a";
    let link = first_external_link(glued, &targets).unwrap();
    assert_eq!(link.raw, "https://example.com/a", "{glued}");
}

/// 插件页不是外部链接，后面跟中文标点也不 panic，正确返回没有外部链接。
#[test]
fn plugin_page_with_trailing_cjk_punctuation_is_not_external() {
    let targets = test_targets(&[("app.grafana", "http://app-grafana.home.example:18480/")]);
    let text = "看下 http://app-grafana.home.example:18480/explore，好了叫我";
    assert!(first_external_link(text, &targets).is_none());
}

/// 整段只有标点或 emoji：没有链接，也不 panic。
#[test]
fn punctuation_or_emoji_only_text_has_no_links() {
    let targets = LinkTargets::default();
    assert!(first_external_link("；，。、！？：", &targets).is_none());
    assert!(first_external_link("🎉🎉，！", &targets).is_none());
}

/// emoji 这类多字节字符贴着链接：链接照样认出来，不 panic。
#[test]
fn emoji_next_to_a_link_keeps_the_link() {
    let targets = LinkTargets::default();
    let link = first_external_link("🎉https://example.com/a，好", &targets).unwrap();
    assert_eq!(link.raw, "https://example.com/a");
}
