//! 由恢复状态、设备验证、确认流程和待保存密钥推出显示字段，以及忘掉会话时的复位。

use wonton_protocol::{
    BackupReminder, DeviceVerification, EncryptionStatus, RecoveryNextStep, RecoveryStatus,
};

use super::super::handoff;

/// 忘掉当前会话时复位确认和交接相关的字段，再重算显示字段（碰 `EncryptionStatus` 就要刷新的不变式）。
pub(in crate::chat) fn forgot_session(encryption: &mut EncryptionStatus) {
    encryption.can_verify_with_other_device = false;
    encryption.verification_flow = None;
    // 交接跟着会话走：下次登录时标记还在就重新摆上（`handoff::prepare`）。
    encryption.key_handoff = None;
    refresh(encryption);
}

/// 由底层输入推出来的显示字段，每次改了恢复状态、设备验证、确认流程或待保存密钥就在这里重算，壳不自己判断
/// （ADR-0076）。所有碰 `EncryptionStatus` 的改动之后都要调它，漏一处字段就带着过期值进壳。
pub(crate) fn refresh(encryption: &mut EncryptionStatus) {
    handoff::settle(encryption);
    let handoff = handoff::receiving(encryption);
    encryption.backup_reminder = if encryption.recovery_key.is_some() {
        Some(BackupReminder::SaveRecoveryKey)
    } else if let Some(waiting) = handoff {
        // 交接期间不提恢复密钥（ADR-0087）；还在看有没有别的设备时什么都不提。
        waiting.then_some(BackupReminder::ContinueOnOtherDevice)
    } else if encryption.recovery == RecoveryStatus::Incomplete {
        Some(BackupReminder::EnterRecoveryKey)
    } else {
        None
    };
    // 重置只在缺密钥、备份残缺时给：备份完好换不掉什么，还让其他设备白白重输密钥；新密钥还没抄完不能作废它。
    encryption.can_reset = encryption.recovery_key.is_none()
        && match encryption.recovery {
            RecoveryStatus::Incomplete => true,
            RecoveryStatus::Disabled => encryption.verification == DeviceVerification::Unverified,
            RecoveryStatus::Enabled | RecoveryStatus::InProgress | RecoveryStatus::Unknown => false,
        };
    encryption.recovery_next_step = match encryption.recovery {
        RecoveryStatus::InProgress => RecoveryNextStep::Progress,
        _ if handoff == Some(true) => RecoveryNextStep::WaitForOtherDevice,
        _ if handoff == Some(false) => RecoveryNextStep::None,
        // 流程进行中这一屏就是流程，主人要密钥入口是壳本地的显示开关。
        RecoveryStatus::Incomplete if encryption.verification_flow.is_some() => {
            RecoveryNextStep::ShowFlow
        }
        RecoveryStatus::Incomplete if encryption.can_verify_with_other_device => {
            RecoveryNextStep::ChooseDeviceOrKey
        }
        RecoveryStatus::Incomplete => RecoveryNextStep::EnterKey,
        // 账号没有备份，输恢复密钥没用；确认是拿到密钥的唯一路。流程进行中时下一步就是它，入口不用再给。
        RecoveryStatus::Disabled
            if encryption.can_verify_with_other_device
                && encryption.verification_flow.is_none() =>
        {
            RecoveryNextStep::ShowFlow
        }
        RecoveryStatus::Disabled | RecoveryStatus::Enabled | RecoveryStatus::Unknown => {
            RecoveryNextStep::None
        }
    };
}
