//! 配额满了按磁盘满报。

use super::*;

/// 配额满了和磁盘满了一样：NAS 上常见。
#[test]
fn a_full_quota_reads_as_no_space() {
    assert!(matches!(
        classify(Errno::DQUOT, "a.txt"),
        ShareError::NoSpace(_)
    ));
}
