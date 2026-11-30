//! 第三方客户端入口开关的持久化和入口模型应用（ADR-0021、ADR-0090）。
//!
//! `checks` 是打开前的检查，`block` 是开不了时要回给 App 的原因，`model` 把开关重算成入口模型，
//! `switch` 改单个开关并回滚，`uninstall` 在卸载前关闭入口，`reconcile` 在启动和对账时重放开关。

mod block;
mod checks;
mod model;
mod reconcile;
mod switch;
mod uninstall;

pub(crate) use block::block_reason;
pub(crate) use reconcile::reconcile;
pub(crate) use switch::set_entry;
pub(crate) use uninstall::close_for_uninstall;

use wonton_protocol::ClientsFailure;

pub(crate) struct ApplyError {
    pub failure: ClientsFailure,
    /// 语言包里的键（`clients-switch-` 开头），或只有服务器知道的细节。
    pub message: String,
    /// 键的变量；细节为空。
    args: Vec<(&'static str, String)>,
    /// 出错后的补充（回滚失败这类），整节拼在后面。
    notes: Vec<(&'static str, ApplyError)>,
}

impl ApplyError {
    /// 本模块自己的固定文案都是键。管理器不带语言，它给的细节只有中文，
    /// 所以套进 `clients-switch-failed`，细节仍看得懂。
    pub(crate) fn localized_message(&self, langs: &crate::plugin::languages::Languages) -> String {
        let args: Vec<(&str, wonton_l10n::Arg<'_>)> = self
            .args
            .iter()
            .map(|(name, value)| (*name, value.as_str().into()))
            .collect();
        let mut text = if self.message.starts_with("clients-switch-") {
            crate::l10n::text(langs, &self.message, &args)
        } else {
            crate::l10n::text(
                langs,
                "clients-switch-failed",
                &[("error", self.message.as_str().into())],
            )
        };
        for (key, cause) in &self.notes {
            let detail = cause.localized_message(langs);
            text.push(' ');
            text.push_str(&crate::l10n::text(
                langs,
                key,
                &[("error", detail.as_str().into())],
            ));
        }
        text
    }

    /// 在整句后面追加一节，类别不变。
    fn note(&mut self, key: &'static str, cause: ApplyError) {
        self.notes.push((key, cause));
    }
}

pub(crate) fn error(failure: ClientsFailure, message: impl Into<String>) -> ApplyError {
    ApplyError {
        failure,
        message: message.into(),
        args: Vec::new(),
        notes: Vec::new(),
    }
}

pub(crate) fn keyed(
    failure: ClientsFailure,
    key: &'static str,
    args: Vec<(&'static str, String)>,
) -> ApplyError {
    ApplyError {
        failure,
        message: key.to_owned(),
        args,
        notes: Vec::new(),
    }
}

/// 开关改完之后的样子：要回给 App 的阻断原因，和这次会不会让应用重启。
pub(crate) struct Applied {
    pub blocked: Option<wonton_protocol::EntryBlock>,
    pub restarts: bool,
}
