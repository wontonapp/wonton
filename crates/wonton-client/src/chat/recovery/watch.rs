//! 跟着加密状态流：把状态写进视图，本机已验证、账号又没备份时自动开一次恢复。

use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

use futures_util::StreamExt;
use wonton_matrix::MatrixSession;
use wonton_protocol::{
    DeviceVerification, EncryptionStatus, RecoveryStatus, SecretString, VerificationCancel,
    VerificationStage,
};

use super::super::ChatLink;
use super::super::view::{recovery, verification};
use super::refresh::refresh;

pub(in crate::chat) async fn watch(chat: Weak<ChatLink>, session: Arc<MatrixSession>) {
    let mut states = std::pin::pin!(session.encryption_states());
    let mut attempted = false;
    while states.next().await.is_some() {
        let Some(link) = chat.upgrade() else { return };
        // 开启恢复时状态流会积累事件；读最新快照，不让排队的旧状态盖掉结果。
        let state = session.encryption_state();
        let resetting = link.resetting_recovery.load(Ordering::Relaxed);
        let mut enable = false;
        link.view.send_modify(|view| {
            let encryption = &mut view.encryption;
            encryption.verification = verification(state.verification);
            if encryption.verification != DeviceVerification::Unverified {
                encryption.can_verify_with_other_device = false;
            }
            if !resetting {
                encryption.recovery = recovery(state.recovery);
            }
            settle_late_keys(encryption);
            refresh(encryption);
            enable = !attempted
                && !resetting
                && encryption.verification == DeviceVerification::Verified
                && encryption.recovery == RecoveryStatus::Disabled
                && encryption.recovery_key.is_none()
                // SAS 的设备不能靠自动新建备份伪装取回了旧密钥；没有的秘密必须报 KeysMissing。
                && encryption.verification_flow.is_none();
        });
        super::super::handoff::finish_if_ready(&link, state);
        if !enable {
            continue;
        }
        attempted = true;
        let before = link.begin_recovery();
        drop(link);
        let result = session.enable_recovery().await;
        let Some(link) = chat.upgrade() else { return };
        match result {
            Ok(key) => {
                link.set_recovery(recovery(session.encryption_state().recovery));
                link.show_recovery_key(SecretString::new(key));
            }
            Err(error) => link.fail_recovery(before, &error),
        }
    }
}

/// 取回密钥过了期限才到齐（旧设备重新联网后答了排着的要秘密请求）：恢复已经开启，`KeysMissing` 不再属实，
/// 结束的流程改成完成。不改的话备份页一边说“已备份”一边说“没取全”，“重新开始”又因为本机已验证而做不了。
///
/// 验证任务在期限过后也认迟到的秘密（见 `verification::keys::finish_keys`），这里补的是它管不到的时候：重连换了会话、
/// 旧的验证任务已经退出，快照还停在 `KeysMissing`。
fn settle_late_keys(encryption: &mut EncryptionStatus) {
    if encryption.recovery != RecoveryStatus::Enabled {
        return;
    }
    if let Some(flow) = encryption.verification_flow.as_mut()
        && flow.stage
            == (VerificationStage::Cancelled {
                reason: VerificationCancel::KeysMissing,
            })
    {
        flow.stage = VerificationStage::Done;
    }
}
