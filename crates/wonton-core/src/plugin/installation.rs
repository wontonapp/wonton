//! 安装和卸载的提交边界；多插件安装保留每层的回滚记录。

mod checked;
mod decision;
mod preconditions;
mod rollback;
mod uninstall;

pub(in crate::plugin) use decision::InstallDecision;
