use super::*;
use wonton_protocol::{
    BackupReminder, DeviceVerification, EncryptionStatus, RecoveryNextStep, RecoveryStatus,
    SecretString, VerificationFlow, VerificationStage,
};

mod next_step;
mod reminder;
mod reset;

fn status(
    recovery: RecoveryStatus,
    verification: DeviceVerification,
    can_verify: bool,
    flow: Option<VerificationFlow>,
    recovery_key: Option<SecretString>,
) -> EncryptionStatus {
    let mut encryption = EncryptionStatus {
        verification,
        recovery,
        recovery_key,
        backup_reminder: None,
        can_verify_with_other_device: can_verify,
        can_reset: false,
        recovery_next_step: RecoveryNextStep::None,
        verification_flow: flow,
        key_handoff: None,
    };
    refresh(&mut encryption);
    encryption
}

fn flow() -> VerificationFlow {
    VerificationFlow {
        flow_id: "flow".into(),
        started_here: true,
        other_device_id: "OLDCOMPUTER".into(),
        other_device_name: None,
        stage: VerificationStage::Compare {
            emoji: Vec::new(),
            decimals: Vec::new(),
        },
    }
}
