use super::Pairings;
use super::core::Core;

/// 失败时两个转发组件看到的：对方的状态（含最近一次的错误）、出站计数和配对表里对方的地址。
pub(crate) fn diagnose(a: &Core, b: &Core, pairings: &Pairings) -> String {
    let side = |name: &str, core: &Core| {
        format!(
            "{name}（{}）：状态 {:?}，出站错误 {:?}，自己现在的地址 {:?}",
            core.id().fmt_short(),
            core.forwarder.watch_status().borrow(),
            core.forwarder.outbound_errors(),
            core.endpoint.addr(),
        )
    };
    format!(
        "{}\n{}\n配对表：{:?}",
        side("A", a),
        side("B", b),
        pairings.lock().unwrap()
    )
}
