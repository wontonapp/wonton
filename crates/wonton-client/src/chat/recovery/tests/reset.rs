use super::*;

/// 真值表（ADR-0076）：重置只在缺密钥、备份残缺时给——恢复残缺，或者账号没有备份而本设备没验证；
/// 备份完好不显示，新密钥还没确认保存也不显示。
#[test]
fn reset_shows_only_when_keys_are_missing_or_backup_broken() {
    for (recovery, verification, can_verify, key, can_reset) in [
        (
            RecoveryStatus::Incomplete,
            DeviceVerification::Unverified,
            false,
            None,
            true,
        ),
        (
            RecoveryStatus::Incomplete,
            DeviceVerification::Verified,
            false,
            None,
            true,
        ),
        (
            RecoveryStatus::Incomplete,
            DeviceVerification::Unknown,
            false,
            None,
            true,
        ),
        (
            RecoveryStatus::Incomplete,
            DeviceVerification::Unverified,
            false,
            Some(SecretString::new("EsTc")),
            false,
        ),
        (
            RecoveryStatus::Disabled,
            DeviceVerification::Unverified,
            true,
            None,
            true,
        ),
        (
            RecoveryStatus::Disabled,
            DeviceVerification::Verified,
            false,
            None,
            false,
        ),
        (
            RecoveryStatus::Disabled,
            DeviceVerification::Unknown,
            false,
            None,
            false,
        ),
        (
            RecoveryStatus::Enabled,
            DeviceVerification::Verified,
            false,
            None,
            false,
        ),
        (
            RecoveryStatus::InProgress,
            DeviceVerification::Unverified,
            false,
            None,
            false,
        ),
        (
            RecoveryStatus::Unknown,
            DeviceVerification::Unknown,
            false,
            None,
            false,
        ),
    ] {
        let encryption = status(recovery, verification, can_verify, None, key);
        assert_eq!(
            encryption.can_reset, can_reset,
            "can_reset 错：{recovery:?} + {verification:?} + 可确认 {can_verify}"
        );
    }
}
