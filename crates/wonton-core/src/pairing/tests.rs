use std::sync::Arc;
use std::time::Duration;

use iroh::{EndpointId, SecretKey};
use wonton_tunnel::pair::{PairHandler, PairResponse, PairingSecret, RejectReason, SECRET_LEN};

use crate::device::Devices;
use crate::l10n;
use crate::members::Members;
use crate::plugin::languages::Languages;

use super::handler::MAX_NAME_CHARS;
use super::{CODE_TTL, CodeKind, OwnerLanguages, Pairing};

fn pairing(ttl: Duration) -> (tempfile::TempDir, Pairing, Arc<Members>) {
    pairing_with(ttl, Arc::new(|| Languages::from_header(None)))
}

fn pairing_with(
    ttl: Duration,
    owner_languages: OwnerLanguages,
) -> (tempfile::TempDir, Pairing, Arc<Members>) {
    let dir = tempfile::tempdir().unwrap();
    let devices = Arc::new(Devices::open(dir.path().join("devices.json")).unwrap());
    let members = Arc::new(Members::open(dir.path().join("members.json")).unwrap());
    let pairing = Pairing::with_ttl(devices, members.clone(), owner_languages, ttl);
    (dir, pairing, members)
}

fn device() -> EndpointId {
    SecretKey::generate().public()
}

fn reason(response: &PairResponse) -> Option<RejectReason> {
    match response {
        PairResponse::Paired => None,
        PairResponse::Rejected { reason, .. } => Some(*reason),
        PairResponse::Joining { .. } => None,
    }
}

#[test]
fn the_first_code_pairs_one_device_and_then_disappears() {
    let (_dir, pairing, _) = pairing(CODE_TTL);
    let first = pairing.first_code().expect("没有设备时有首次配对码");
    let again = pairing.first_code().unwrap();
    assert_eq!(again.secret, first.secret, "码还新时状态页刷新不换码");

    let phone = device();
    assert_eq!(reason(&pairing.pair(phone, &first.secret, "手机")), None);
    assert!(pairing.devices().contains(&phone));
    assert!(pairing.first_code().is_none(), "有设备后状态页不再出码");
    // 回应可能在慢中继上丢了：同一台设备拿同一个码重发，幂等地再回一次 `paired`，登记表不变。
    assert_eq!(reason(&pairing.pair(phone, &first.secret, "重发")), None);
    assert_eq!(pairing.devices().list().len(), 1);
    assert_eq!(
        reason(&pairing.pair(device(), &first.secret, "别人")),
        Some(RejectReason::Used)
    );
}

#[test]
fn a_leftover_first_code_is_closed_once_a_device_is_paired() {
    let (_dir, pairing, _) = pairing(CODE_TTL);
    let mine = pairing.first_code().unwrap();
    // 另一个首次配对码（比如另一个浏览器标签页在旧码快过期时拿到的新码）。
    let stale = pairing.issue(CodeKind::First, None);
    assert_eq!(reason(&pairing.pair(device(), &mine.secret, "手机")), None);
    assert_eq!(
        reason(&pairing.pair(device(), &stale.secret, "别人")),
        Some(RejectReason::Closed)
    );
    // 主人发的码照样能加设备。
    let invite = pairing.issue(CodeKind::Invite, None);
    assert_eq!(
        reason(&pairing.pair(device(), &invite.secret, "平板")),
        None
    );
    assert_eq!(pairing.devices().list().len(), 2);
}

/// 主人发的码只用一次：换一台设备拿同一个码来是 `used`，同一台设备重发（回应丢了）仍幂等地回 `paired`。
#[test]
fn an_invite_code_pairs_one_device_and_stays_valid_only_for_its_retries() {
    let (_dir, pairing, _) = pairing(CODE_TTL);
    let invite = pairing.issue(CodeKind::Invite, None);
    let phone = device();
    assert_eq!(reason(&pairing.pair(phone, &invite.secret, "手机")), None);
    assert_eq!(reason(&pairing.pair(phone, &invite.secret, "重发")), None);
    assert_eq!(
        reason(&pairing.pair(device(), &invite.secret, "平板")),
        Some(RejectReason::Used)
    );
    assert_eq!(pairing.devices().list().len(), 1);
}

#[test]
fn expired_unknown_and_reused_codes_say_why() {
    let (_dir, pairing, _) = pairing(Duration::from_millis(50));
    let invite = pairing.issue(CodeKind::Invite, None);
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(
        reason(&pairing.pair(device(), &invite.secret, "手机")),
        Some(RejectReason::Expired)
    );
    let unknown = PairingSecret::from_bytes([9; SECRET_LEN]);
    assert_eq!(
        reason(&pairing.pair(device(), &unknown, "手机")),
        Some(RejectReason::UnknownCode)
    );
    assert!(pairing.devices().is_empty());
}

#[test]
fn device_names_are_trimmed_to_a_reasonable_length() {
    let (_dir, pairing, _) = pairing(CODE_TTL);
    let code = pairing.issue(CodeKind::Invite, None);
    let phone = device();
    let long = "长".repeat(200);
    assert_eq!(reason(&pairing.pair(phone, &code.secret, &long)), None);
    let name = pairing.devices().list()[0].name.clone().unwrap();
    assert_eq!(name.chars().count(), MAX_NAME_CHARS);
}

#[test]
fn rejections_follow_the_owner_language() {
    let message = |header: &str| {
        let langs = Languages::from_header(Some(header));
        let (_dir, pairing, _) = pairing_with(CODE_TTL, Arc::new(move || langs.clone()));
        match pairing.pair(
            device(),
            &PairingSecret::from_bytes([9; SECRET_LEN]),
            "手机",
        ) {
            PairResponse::Rejected { message, .. } => message,
            PairResponse::Paired | PairResponse::Joining { .. } => panic!("未知码应该被拒"),
        }
    };
    let ja = message("ja");
    let fr = message("fr-FR");
    assert_eq!(ja, {
        let expected = l10n::CATALOG.negotiate(&["ja"]);
        l10n::CATALOG.format(expected, "gateway-pair-unknown-code", &[])
    });
    assert_ne!(ja, fr, "拒绝文案跟着主人的语言协商");
}

/// 吊销以后同一台设备拿用过的码重发，不能因为幂等又配回来：回 `used`，登记表里仍然没有它。
#[test]
fn a_revoked_device_cannot_reuse_its_code() {
    let (_dir, pairing, _) = pairing(CODE_TTL);
    let invite = pairing.issue(CodeKind::Invite, None);
    let phone = device();
    assert_eq!(reason(&pairing.pair(phone, &invite.secret, "手机")), None);
    assert!(pairing.devices().remove(&phone).unwrap());
    assert_eq!(
        reason(&pairing.pair(phone, &invite.secret, "重发")),
        Some(RejectReason::Used)
    );
    assert!(!pairing.devices().contains(&phone));
}
