//! 中继表的本地编辑规则：地址校验、加/改/删/挪档、令牌为空串的清掉语义、只读表。
//!
//! 按被测行为分在下面的子模块里；夹具在 `common`。

mod address;
mod common;
mod edit;
mod link;
mod moving;
mod read_only;
mod snapshot;
