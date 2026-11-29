//! 安装超时的清单字段。

use super::*;

#[test]
fn the_install_deadline_needs_spec_0_14() {
    let manifest = json!({"install_timeout_secs": 900});
    let found = problems(&document("0.13", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("x-wonton.install_timeout_secs"),
        "{found:?}"
    );
    assert!(problems(&document("0.14", manifest, plain())).is_empty());
}
