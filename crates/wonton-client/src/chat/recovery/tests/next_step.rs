use super::*;

/// 每个类别一屏（ADR-0076）：输入框、两条路并列、设备确认这条路、进度、没有。
#[test]
fn next_step_covers_every_screen() {
    for (recovery, can_verify, flow, key, step) in [
        // 残缺：没有别的设备给输入框；有别的设备两条路并列；流程进行中这一屏就是流程。
        (
            RecoveryStatus::Incomplete,
            false,
            None,
            None,
            RecoveryNextStep::EnterKey,
        ),
        (
            RecoveryStatus::Incomplete,
            true,
            None,
            None,
            RecoveryNextStep::ChooseDeviceOrKey,
        ),
        (
            RecoveryStatus::Incomplete,
            true,
            Some(flow()),
            None,
            RecoveryNextStep::ShowFlow,
        ),
        (
            RecoveryStatus::Incomplete,
            false,
            Some(flow()),
            None,
            RecoveryNextStep::ShowFlow,
        ),
        // 没设备份：有别的已验证设备就请它确认（这是拿到密钥的唯一路）；流程进行中入口不用再给。
        (
            RecoveryStatus::Disabled,
            true,
            None,
            None,
            RecoveryNextStep::ShowFlow,
        ),
        (
            RecoveryStatus::Disabled,
            true,
            Some(flow()),
            None,
            RecoveryNextStep::None,
        ),
        (
            RecoveryStatus::Disabled,
            false,
            None,
            None,
            RecoveryNextStep::None,
        ),
        // 其余状态没有要主人做的，除了恢复进行中画进度。
        (
            RecoveryStatus::InProgress,
            false,
            None,
            None,
            RecoveryNextStep::Progress,
        ),
        (
            RecoveryStatus::InProgress,
            true,
            Some(flow()),
            None,
            RecoveryNextStep::Progress,
        ),
        (
            RecoveryStatus::Enabled,
            false,
            None,
            None,
            RecoveryNextStep::None,
        ),
        (
            RecoveryStatus::Unknown,
            false,
            None,
            None,
            RecoveryNextStep::None,
        ),
        // 待保存的新密钥照旧是“先抄下来”，不给下一步。
        (
            RecoveryStatus::Enabled,
            false,
            None,
            Some(SecretString::new("EsTc")),
            RecoveryNextStep::None,
        ),
    ] {
        let encryption = status(
            recovery,
            DeviceVerification::Unverified,
            can_verify,
            flow.clone(),
            key,
        );
        assert_eq!(
            encryption.recovery_next_step, step,
            "recovery_next_step 错：{recovery:?} + 可确认 {can_verify} + 流程 {flow:?}"
        );
    }
}
