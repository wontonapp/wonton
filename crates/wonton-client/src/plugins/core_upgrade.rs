//! 核心一键升级的状态机（ADR-0025 的“App 显示”）：结论只从核心的报告和断开前它给的时限推出来，壳只渲染。
//! 最后看到的“升级中”和主人跳过的版本存在本机，App 被杀后重开也接得上。

mod actions;
mod call;
mod local;
mod persist;
mod poll;
mod publish;
mod view;

pub(super) use local::UpgradeLocal;
