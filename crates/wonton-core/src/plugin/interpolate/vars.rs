//! 插值用的变量表，和实际求值到的变量记录。

use std::collections::{BTreeMap, BTreeSet};

/// 插值用的变量表。
pub type Vars = BTreeMap<String, String>;

/// 实际求值的变量；转义和没有求值的分支不计入。
pub type UsedVars = BTreeSet<String>;

pub(super) fn record(used: &mut UsedVars, name: &str) {
    if !used.contains(name) {
        used.insert(name.to_owned());
    }
}
