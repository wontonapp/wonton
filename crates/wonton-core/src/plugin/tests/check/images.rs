//! 图标和截图的处理：尺寸、格式、透明角，与商店一致。

use super::common::*;

#[tokio::test]
async fn icons_and_screenshots_are_processed_like_the_store_does() {
    let shots = compose(UNPINNED, "").replace(
        "[shots/1.png]",
        "[shots/1.png, shots/gif.png, shots/tall.png]",
    );
    let dir = repo(&shots);
    write(dir.path(), "shots/gif.png", b"GIF89a");
    write(dir.path(), "shots/tall.png", &png(600, 900));
    let wide = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24"/>"#;
    write(dir.path(), "icon.svg", wide.as_bytes());
    let report = run(dir.path(), false).await.unwrap();
    let [icon, gif] = &report.problems[..] else {
        panic!("{report:?}")
    };
    // check 的外层说明仍是核心写死的中文，内层原因走目录（默认英文）。
    let viewbox = crate::l10n::text(
        &super::langs(),
        "plugin-install-img-svg-viewbox",
        &[("width", "48".into()), ("height", "24".into())],
    );
    assert!(
        icon.starts_with("icon icon.svg: ") && icon.contains(&viewbox),
        "{icon}"
    );
    let gif_format = crate::l10n::text(
        &super::langs(),
        "plugin-install-img-is-format",
        &[("format", "Gif".into())],
    );
    assert!(
        gif.starts_with("screenshot shots/gif.png: ") && gif.contains(&gif_format),
        "{gif}"
    );
    for expected in ["shots/tall.png is 600×900", "landscape and portrait"] {
        assert!(
            report.warnings.iter().any(|w| w.contains(expected)),
            "{expected}：{report:?}"
        );
    }

    let round = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2"><circle cx="1" cy="1" r="1" fill="#000"/></svg>"##;
    write(dir.path(), "icon.svg", round.as_bytes());
    let report = run(dir.path(), false).await.unwrap();
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("transparent corners")),
        "{report:?}"
    );
}
