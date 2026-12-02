//! 中继表设置页（ADR-0048）：经本地代理读写家里服务器的中继表。
//!
//! 表和档位由核心管。App 只在核心最近给的那一份上改：加、改、删、挪档、n0 兜底都先改本机这份并把
//! `dirty` 标起来，「存下来」才把整张表经 `PUT /_wonton/api/relays` 交回去，核心合并后回一整份新的替换掉本机这份；
//! 「丢弃」直接回到核心最近给的那一份。请求走本地代理，核心凭隧道身份认出这台已配对设备，和配对码一样。
//!
//! 表由 `WONTON_RELAYS` 固定时整张只读；某一条由核心标成不能改时，改它当场拒绝，不等到保存。
//! 保存期间进一步的改动和保存都按「正在保存」拒掉，因为保存交出去的是发起那一刻的整张表。
//!
//! 门面：对外只留类型和入口，按职责分在下面的模块里——读写流程、请求、本机编辑、地址校验、快照应用、文案。

mod edit;
mod link;
#[cfg(test)]
#[path = "relays_tests/mod.rs"]
mod relays_tests;
mod request;
mod text;
mod validate;
mod view;

use wonton_protocol::RelaySettingsSnapshot;

// 只有测试经 `super::*` 用。
#[cfg(test)]
use wonton_protocol::{
    CoreError, ProxySettings, RelaySettingEntry, RelaySettingsPhase, RelaySettingsView,
    RelaySource, RelayState, SecretString,
};

pub(crate) use edit::{add, move_entry, remove, set_n0, update};
pub(super) use request::Target;
pub(super) use text::{invalid, l10n_text, l10n_text_with, not_ready};
pub(crate) use validate::{token_value, validate_url};
pub(super) use view::{apply_snapshot, fail_load, update_from};

/// 本机对中继表的最近一份核心快照，和作废在途回应的代数。
///
/// 每次请求和本地编辑都加一代：迟到的读或保存回来时，哦对不上就丢掉，不盖掉更新的状态。
#[derive(Default)]
pub(crate) struct RelaysState {
    snapshot: Option<RelaySettingsSnapshot>,
    epoch: u64,
}
