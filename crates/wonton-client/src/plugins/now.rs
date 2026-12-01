//! 一键安装、一键升级（ADR-0017 的“一键更新”）：核心取预览、判断要不要请主人拿主意，不用拿主意的直接开始。
//! 单项要拿主意的放确认页；批量更新留逐项结果，需要决定的由主人从行内打开。

mod batch;
mod confirm;
mod pending;
mod start;
mod updatable;

#[cfg(test)]
mod tests;

pub(super) use updatable::updatable;
