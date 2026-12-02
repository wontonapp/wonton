//! 带设备的确认卡片回答后带上设备。

use super::super::super::ClientCore;
use wonton_protocol::Action;

/// 带设备的安装卡片：同意以后卡片结束，结果里是随回答带上的设备 ID。
#[test]
fn answering_the_device_card_reports_the_devices_sent() {
    let dir = std::env::temp_dir().join(format!("wonton-ui-fake-devices-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let core = ClientCore::new_ui_fake(dir.to_string_lossy().into_owned()).unwrap();
    let card = core.confirmations().pending.remove(0).card;
    assert!(card.devices.iter().all(|device| !device.chosen));
    let devices = crate::toggle_device(
        card.devices,
        "disk:/dev/disk/by-id/ata-WDC_WD40EFRX-68N32N0".into(),
    );
    core.dispatch(Action::Chat {
        action: wonton_protocol::ChatAction::AnswerConfirmation {
            id: card.id,
            answer: wonton_protocol::Answer::Approve,
            choice_id: None,
            secrets: Default::default(),
            settings: Default::default(),
            devices: crate::chosen_device_ids(devices, card.permissions),
        },
    })
    .unwrap();
    let view = core.confirmations();
    assert!(view.pending.is_empty());
    assert_eq!(
        view.finished[0].card.state,
        wonton_protocol::ConfirmationState::Succeeded {
            message: "disk:/dev/disk/by-id/ata-WDC_WD40EFRX-68N32N0".into()
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}
