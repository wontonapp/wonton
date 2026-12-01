//! 对账用例共用的夹具：读回记录里记下的全部凭据值。

use super::*;

/// 记下的全部凭据值：`{名字: 值}`。
pub(crate) fn stored_keys(bed: &Bed) -> BTreeMap<String, String> {
    let stored =
        std::fs::read_to_string(bed._dir.path().join("plugins/model-keys/app.test.json")).unwrap();
    let file: serde_json::Value = serde_json::from_str(&stored).unwrap();
    serde_json::from_value(file["keys"].clone()).unwrap()
}
