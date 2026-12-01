//! 假数据入口下的两处钩子：发送被拒的模拟和“添加服务器”换成配对页。

use std::sync::atomic::{AtomicUsize, Ordering};

use wonton_l10n::l10n;
use wonton_protocol::{HomeAction, TimelineAction};

use super::super::*;

/// 假数据下已经试过几次发送，`WONTON_UI_FAIL_SEND` 按它数前几次该拒。
static UI_FAKE_SENDS: AtomicUsize = AtomicUsize::new(0);

#[uniffi::export]
impl ClientCore {
    /// 假数据入口下照走真逻辑的时间线操作：拿掉附件只动本机的附件区，发送照样要过核心的检查。
    ///
    /// 只有走输入框的 `SendComposer` 查附件区：真核心的 `send_text` / `send_image` 都不看它
    /// （`chat/send.rs`），命令和旁聊贴图有空附件失败也照发。
    pub(super) fn dispatch_ui_fake_composer(
        &self,
        action: &TimelineAction,
    ) -> Result<(), CoreError> {
        // `WONTON_UI_FAIL_SEND=<n>`：接下来 n 次发送都照附件传不上去的样子拒掉；数字缺省或不是数字时算 1，
        // 够测“第一张被拒、后面的照发”。没有这个变量就都照发。
        let is_send = matches!(
            action,
            TimelineAction::SendText { .. }
                | TimelineAction::SendImage { .. }
                | TimelineAction::SendComposer { .. }
        );
        if is_send {
            let failed = UI_FAKE_SENDS.fetch_add(1, Ordering::SeqCst);
            let limit = std::env::var("WONTON_UI_FAIL_SEND")
                .map_or(0, |value| value.trim().parse().unwrap_or(1));
            if failed < limit {
                return Err(CoreError::InvalidInput {
                    reason: l10n!(CATALOG, language(), "composer-has-failed"),
                });
            }
        }
        match action {
            TimelineAction::RemoveAttachment { .. } => {
                self.composer_action(&self.scope(), action.clone())
            }
            // 假数据没有真上传，附件区的失败由 `fail_attachment_for_test` 写；被拒就中止，不往假时间线补。
            // 过了拒绝才有附言：补进假时间线、清附件区，返回 Ok 让外层继续开假链。
            TimelineAction::SendComposer { target, body, .. } => {
                #[cfg(not(feature = "ui-fake"))]
                let _ = body;
                self.scope().composer.reject_if_failed(&target.room_id)?;
                self.scope().composer.clear_for_test(&target.room_id);
                #[cfg(feature = "ui-fake")]
                if !body.is_empty() {
                    self.ui_fake_timelines
                        .timeline_action(TimelineAction::SendText {
                            target: target.clone(),
                            body: body.clone(),
                            reply_to: None,
                            mentions: Vec::new(),
                        });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// 假数据下的服务器开关：设置里“添加服务器”换成配对页，取消退出。
    #[cfg_attr(not(feature = "ui-fake"), allow(dead_code))]
    pub(super) fn dispatch_ui_fake_home(&self, action: HomeAction) {
        match action {
            HomeAction::AddServer => self.servers.seed_adding_ui_fake(true),
            HomeAction::CancelAddServer => self.servers.seed_adding_ui_fake(false),
            _ => {}
        }
    }
}
