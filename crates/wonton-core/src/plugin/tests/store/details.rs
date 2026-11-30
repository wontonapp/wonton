//! 详情页：第一步步骤和隔离提示按请求的语言给。

use super::common::*;

#[tokio::test]
async fn store_details_show_the_first_time_steps_in_the_requested_language() {
    use super::super::languages::Languages;

    let index = tempfile::tempdir().unwrap();
    let mut source = compose("1.0.0", "nginx").replace("spec: '0.4'", "spec: '0.11'");
    source.push_str(
        "  setup: {zh: \"用 admin 登录后改密码\", en: \"Sign in as admin, then change the password\"}\n",
    );
    write_index(index.path(), &source, ICON);
    let bed = bed(index.path(), false).await;
    let cases = [
        ("zh-Hans", "用 admin 登录后改密码"),
        ("en-US", "Sign in as admin, then change the password"),
    ];
    for (language, expected) in cases {
        let detail = bed
            .m
            .store_plugin("github:acme/hello", &Languages::from_header(Some(language)))
            .await
            .unwrap();
        assert_eq!(detail.setup.as_deref(), Some(expected));
    }

    // 装着的版本带步骤、商店里的新版本没有、还换了链接：详情页保留步骤，链接用商店的。
    let installable = source.replace("  icon: icon.svg\n", "");
    let installed = format!("{installable}  homepage: https://old.example\n");
    bed.m
        .install(&installed, &[], Languages::from_header(Some("zh-Hans")))
        .await
        .unwrap();
    let newer = format!(
        "{}  homepage: https://new.example\n",
        compose("1.1.0", "nginx").replace("spec: '0.4'", "spec: '0.11'")
    );
    write_index(index.path(), &newer, ICON);
    let detail = bed
        .m
        .store_plugin(
            "github:acme/hello",
            &Languages::from_header(Some("zh-Hans")),
        )
        .await
        .unwrap();
    assert_eq!(detail.setup.as_deref(), Some("用 admin 登录后改密码"));
    assert_eq!(detail.homepage.as_deref(), Some("https://new.example"));
}
#[tokio::test]
async fn store_details_warn_about_isolation_before_install_in_the_requested_language() {
    use super::super::languages::Languages;

    for isolation in [None, Some(false), Some(true)] {
        let index = tempfile::tempdir().unwrap();
        let mut source = compose("1.0.0", "nginx");
        if let Some(value) = isolation {
            source.push_str(&format!(
                "  webui: {{service: web, port: 8080, cross_origin_isolated: {value}}}\n"
            ));
        }
        write_index(index.path(), &source, ICON);
        let bed = bed(index.path(), false).await;
        let mut localized = Vec::new();
        for language in ["zh-Hans", "en-US"] {
            let detail = bed
                .m
                .store_plugin("github:acme/hello", &Languages::from_header(Some(language)))
                .await
                .unwrap();
            assert!(detail.installed.is_none());
            if isolation == Some(true) {
                let [notice] = detail.notices.as_slice() else {
                    panic!("{detail:?}")
                };
                assert!(notice.emphasis);
                localized.push(notice.text.clone());
            } else {
                assert!(detail.notices.is_empty(), "{detail:?}");
            }
        }
        if isolation == Some(true) {
            assert_ne!(localized[0], localized[1]);
            assert!(!localized[0].is_ascii());
            assert!(localized[1].is_ascii());
        }
    }
}
