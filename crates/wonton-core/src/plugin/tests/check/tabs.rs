//! 网页标签的图标处理和标题长度提醒。

use super::super::views::TAB_ICON;
use super::common::*;

#[tokio::test]
async fn plugin_check_processes_tab_png_and_svg_and_rejects_opaque_png() {
    let tabs = "  webui: {service: web, port: 8080}\n  tabs:\n    - id: feed\n      title: {zh: 动态, en: Feed}\n      icon: tabs/feed.png\n      icon_selected: tabs/feed.svg\n      path: /feed\n    - id: opaque\n      title: {zh: 实心, en: Opaque}\n      icon: tabs/opaque.png\n      path: /opaque";
    let dir = repo(&compose(UNPINNED, tabs));
    write(dir.path(), "tabs/feed.png", &tab_png());
    write(dir.path(), "tabs/feed.svg", TAB_ICON.as_bytes());
    write(dir.path(), "tabs/opaque.png", &png(256, 256));

    let report = run(dir.path(), false).await.unwrap();
    assert!(
        report.problems.iter().any(|problem| {
            problem.contains("tabs[1].icon")
                && problem.contains(&crate::l10n::text(
                    &super::langs(),
                    "plugin-install-img-tab-icon-alpha",
                    &[],
                ))
        }),
        "{report:?}"
    );
    assert!(
        !report
            .problems
            .iter()
            .any(|problem| problem.contains("tabs[0]")),
        "{report:?}"
    );
}

#[tokio::test]
async fn plugin_check_warns_about_long_tab_titles() {
    let tabs = "  webui: {service: web, port: 8080}\n  tabs:\n    - id: feed\n      title: {zh: 动态页面标签, en: FeedAndNews}\n      icon: tabs/feed.svg\n      path: /feed";
    let dir = repo(&compose(UNPINNED, tabs));
    write(dir.path(), "tabs/feed.svg", TAB_ICON.as_bytes());

    let report = run(dir.path(), false).await.unwrap();
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.contains("tabs[0].title")),
        "{report:?}"
    );
}
