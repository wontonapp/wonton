//! 主人发起的重置和用恢复密钥取回，以及新密钥的展示、进行中和失败。

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_l10n::l10n;
use wonton_matrix::Error;
use wonton_protocol::{ChatFailure, ChatProblem, CoreError, RecoveryStatus, SecretString};

use super::super::view::failure;
use super::super::view::recovery;
use super::super::{ChatLink, invalid, login};
use super::refresh::refresh;
use crate::l10n::{CATALOG, language};

impl ChatLink {
    /// 重置恢复。先要登录令牌：要不到就还什么都没动，账号保持原样。之后 SDK 一上来就删备份，中途失败时账号可能
    /// 停在“没有备份”，所以失败后显示实际状态，不放回原来的。
    pub(in crate::chat) fn reset_recovery(self: &Arc<Self>) -> Result<(), CoreError> {
        let lang = language();
        let session = self.current()?;
        let not_connected = || CoreError::NotReady {
            reason: l10n!(CATALOG, lang, "chat-recovery-not-connected"),
        };
        let proxy = self.home.view().proxy.ok_or_else(not_connected)?;
        let core_url = self.home.core_url().ok_or_else(not_connected)?;
        // 重置在流程进行中也是唯一出路（ADR-0076）：先取消进行中的确认，取消发不出去也照常重置。
        self.cancel_active_verification();
        let chat = self.clone();
        let before = self.begin_recovery();
        self.resetting_recovery.store(true, Ordering::Relaxed);
        self.runtime.spawn(async move {
            let token =
                match login::login_token(&core_url, &proxy, login::LOGIN_TOKEN_TIMEOUT).await {
                    Ok(token) => token,
                    Err((reason, message)) => {
                        tracing::info!("could not get a login token to reset recovery: {message}");
                        chat.resetting_recovery.store(false, Ordering::Relaxed);
                        // 这时账号还没动，主人只需要知道这个，原文留在日志里。
                        let message = match reason {
                            ChatFailure::Unauthorized => message,
                            _ => l10n!(CATALOG, lang, "chat-recovery-reset-no-response"),
                        };
                        chat.show_recovery_failure(before, reason, message);
                        return;
                    }
                };
            let result = session
                .reset_recovery(&token.login_type, &token.token)
                .await;
            chat.resetting_recovery.store(false, Ordering::Relaxed);
            let now = recovery(session.encryption_state().recovery);
            match result {
                Ok(key) => {
                    chat.set_recovery(now);
                    // 重置换了新身份：旧身份的确认流程一并收掉，备份页只讲新身份的事。
                    chat.view.send_modify(|view| {
                        view.encryption.verification_flow = None;
                        refresh(&mut view.encryption);
                    });
                    chat.show_recovery_key(SecretString::new(key));
                }
                Err(error) => chat.fail_recovery(now, &error),
            }
        });
        Ok(())
    }

    /// 用主人输入的恢复密钥恢复。密钥用完即弃，不存。
    pub(in crate::chat) fn recover(
        self: &Arc<Self>,
        recovery_key: &SecretString,
    ) -> Result<(), CoreError> {
        let key = recovery_key.expose().trim().to_owned();
        if key.is_empty() {
            return Err(invalid(&l10n!(
                CATALOG,
                language(),
                "chat-recovery-empty-key"
            )));
        }
        let session = self.current()?;
        let chat = self.clone();
        let before = self.begin_recovery();
        self.runtime.spawn(async move {
            if let Err(error) = session.recover(&key).await {
                chat.fail_recovery(before, &error);
            }
        });
        Ok(())
    }

    /// 把刚生成的恢复密钥给主人看，直到主人确认已经另外保存。先存到本机，App 在那之前被关掉，下次启动还能看到；
    /// 存不下就如实报出来，主人要趁现在抄下。
    pub(super) fn show_recovery_key(&self, key: SecretString) {
        let saved = self.storage.save_recovery_key(&key);
        self.view.send_modify(|view| {
            view.encryption.recovery_key = Some(key);
            refresh(&mut view.encryption);
            if let Err(error) = saved {
                view.problem = Some(ChatProblem {
                    reason: ChatFailure::Upstream,
                    message: l10n!(
                        CATALOG,
                        language(),
                        "chat-recovery-key-not-saved",
                        reason = error.to_string()
                    ),
                });
            }
        });
    }

    pub(super) fn begin_recovery(&self) -> RecoveryStatus {
        let before = self.view.borrow().encryption.recovery;
        self.set_recovery(RecoveryStatus::InProgress);
        before
    }

    /// 失败时恢复状态流不一定有新状态，要放回原来的，否则界面一直转圈。
    pub(super) fn fail_recovery(&self, before: RecoveryStatus, error: &Error) {
        tracing::info!("recovery failed: {error}");
        let message = match error {
            Error::InvalidInput(reason) | Error::NotReady(reason) => reason.clone(),
            other => other.to_string(),
        };
        self.show_recovery_failure(before, failure(error), message);
    }

    fn show_recovery_failure(&self, before: RecoveryStatus, reason: ChatFailure, message: String) {
        self.view.send_modify(|view| {
            view.encryption.recovery = before;
            refresh(&mut view.encryption);
            view.problem = Some(ChatProblem { reason, message });
        });
    }

    pub(super) fn set_recovery(&self, status: RecoveryStatus) {
        self.view.send_modify(|view| {
            view.encryption.recovery = status;
            refresh(&mut view.encryption);
        });
    }
}
