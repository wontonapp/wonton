//! 回收槽和临时名字在外面按路径打不开。

use super::*;

/// 回收槽和没放好的上传在 0700 或者私有名字后面，核心可能以 root 打开：外面给的路径到不了。
#[test]
fn private_names_cannot_be_reached_from_outside() {
    let f = fixture();
    let transfers = f.root.join(TRANSFERS);
    left_halfway(&transfers, 3, "合同.pdf", "secret");
    fs::write(transfers.join(".wonton-upload-abc"), "half").unwrap();
    fs::write(transfers.join(".WONTON-other"), "x").unwrap();
    for path in [
        "transfers/.wonton-trash/3/合同.pdf",
        "transfers/.WONTON-TRASH/3/合同.pdf",
        "transfers/.wonton-upload-abc",
        "transfers/.WONTON-other",
        ".wonton-trash/a.txt",
    ] {
        let refused = f.shares.open(&reference(path));
        assert!(matches!(refused, Err(ShareError::Refused(_))), "{path}");
    }
    let refused = f.shares.open_dir(TRANSFERS, &[".wonton-trash".to_owned()]);
    assert!(matches!(refused, Err(ShareError::Refused(_))));
}
