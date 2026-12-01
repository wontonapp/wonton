//! 引用拆成共享文件夹和路径，能逃出共享文件夹的拒绝。

use super::*;

#[test]
fn references_split_into_share_and_path() {
    let parsed = ShareRef::parse("wonton-share:photos/2025/07/IMG%201234.jpg").unwrap();
    assert_eq!(parsed.share, "photos");
    assert_eq!(parsed.path, ["2025", "07", "IMG 1234.jpg"]);
    assert_eq!(parsed.file_name(), "IMG 1234.jpg");
}

#[test]
fn references_that_could_escape_the_share_are_refused() {
    for uri in [
        "wonton-share:/etc/passwd",
        "wonton-share:photos/../secrets/a",
        "wonton-share:photos/./a",
        "wonton-share:photos//a",
        "wonton-share:photos/a/",
        "wonton-share:photos",
        "wonton-share:..",
        "wonton-share:photos/%2E%2E/a",
        "wonton-share:photos/%2e%2e%2fetc%2fpasswd",
        "wonton-share:photos/a%2Fb",
        "wonton-share:photos/a%00b",
        "wonton-share:photos/%FF",
        "file:///etc/passwd",
        "https://example.com/a",
    ] {
        assert!(ShareRef::parse(uri).is_err(), "{uri}");
    }
}
