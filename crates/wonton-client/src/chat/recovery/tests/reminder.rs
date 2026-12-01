use super::*;

/// 备份提醒照旧：待保存的密钥最要紧，其次是要输密钥。
#[test]
fn reminder_keeps_its_existing_truth_table() {
    let pending = status(
        RecoveryStatus::Enabled,
        DeviceVerification::Verified,
        false,
        None,
        Some(SecretString::new("EsTc")),
    );
    assert_eq!(
        pending.backup_reminder,
        Some(BackupReminder::SaveRecoveryKey)
    );
    let missing = status(
        RecoveryStatus::Incomplete,
        DeviceVerification::Unverified,
        false,
        None,
        None,
    );
    assert_eq!(
        missing.backup_reminder,
        Some(BackupReminder::EnterRecoveryKey)
    );
    let fine = status(
        RecoveryStatus::Enabled,
        DeviceVerification::Verified,
        false,
        None,
        None,
    );
    assert_eq!(fine.backup_reminder, None);
}
