//! 能力依赖的提供方选择：默认提供方、使用方自己的选择、提供方移除时的占用检查与卸载预览，
//! 以及随卸载和升级剪掉不再有效的选择与连接。
//!
//! 默认提供方和继承默认的连接在 `defaults`，使用方的选择在 `choice`，占用检查在
//! `dependents`，卸载预览在 `uninstall`，移除记录在 `removal`，剪掉不再提供的连接在 `prune`；
//! 这里只留模块声明。

mod choice;
mod defaults;
mod dependents;
mod prune;
mod removal;
mod uninstall;
