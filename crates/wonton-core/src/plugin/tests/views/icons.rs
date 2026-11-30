//! 图标不合规时预览和安装都报输入错误，装不进去。

use super::super::super::fake_docker::FakeDocker;
use super::super::manager::manager_with;
use super::common::*;

#[tokio::test]
async fn invalid_icons_fail_the_preview_and_the_install() {
    let (_docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let m = manager_with(engine, &dir);
    let wide = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24"/>"#;
    let err = m
        .preview_install(&photos(wide), &english())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "invalid_input");
    // 期望值用目录本身格式化出来；reason 是图片 worker 的原话（英文），只核对目录里的固定前缀。
    let prefix = crate::l10n::text(
        &english(),
        "plugin-install-install-icon-error",
        &[("path", "icon.svg".into()), ("reason", "".into())],
    );
    assert!(err.to_string().starts_with(prefix.trim_end()), "{err}");
    let err = m
        .install_package(photos(wide), &[], super::langs())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "invalid_input");
    assert!(m.installed(&english()).plugins.is_empty());
}
