//! 出网代理的设置页（ADR-0023 的“接口：App 和核心”）：取设置和探测结果，改设置前算出要不要主人确认重启。

mod load;
mod probe;
mod save;
mod view;

/// 出网代理设置的接口路径。
pub(super) const PATH: [&str; 1] = ["egress-proxy"];
