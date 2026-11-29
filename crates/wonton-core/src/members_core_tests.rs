use std::fs;

use wonton_protocol::{MemberInvite, MemberStatus, OwnerProfileUpdate};

use super::*;

#[test]
fn invite_survives_a_restart_and_removed_usernames_are_never_reused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("members.json");
    let members = Members::open(&path).unwrap();
    members.invite(MemberRecord::for_test("alice")).unwrap();
    members.set_role("alice", "admin").unwrap();
    members.remove("alice", false, true).unwrap();

    let reopened = Members::open(&path).unwrap();
    let alice = reopened.get("alice").unwrap();
    assert_eq!(alice.status, MemberStatus::Removed);
    assert_eq!(alice.role_id, "admin", "角色跟着记录走");
    assert!(reopened.taken("alice"), "移除后用户名不再分配");
    assert!(matches!(
        reopened.invite(MemberRecord::for_test("alice")),
        Err(MembersError::NotFound(_))
    ));
}

#[test]
fn a_damaged_record_stops_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("members.json");
    fs::write(&path, "{").unwrap();
    assert!(matches!(
        Members::open(&path),
        Err(MembersError::Corrupt { .. })
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "{", "不覆盖坏记录");
}

#[test]
fn removed_members_get_no_codes_and_joining_emits_events() {
    let dir = tempfile::tempdir().unwrap();
    let members = Members::open(dir.path().join("members.json")).unwrap();
    let mut events = members.subscribe();
    members.invite(MemberRecord::for_test("bob")).unwrap();
    members.mark_joined("bob").unwrap();
    match events.try_recv() {
        Ok(MemberEvent::Joined { username }) => assert_eq!(username, "bob"),
        other => panic!("要发 Joined 事件：{other:?}"),
    }
    let code = members.issue_pairing_code("bob").unwrap();
    members.remove("bob", false, false).unwrap();
    match events.try_recv() {
        Ok(MemberEvent::Removed { username, .. }) => assert_eq!(username, "bob"),
        other => panic!("要发 Removed 事件：{other:?}"),
    }
    assert!(matches!(
        members.issue_pairing_code("bob"),
        Err(MembersError::Removed(_))
    ));
    let devices = crate::device::Devices::open(dir.path().join("devices.json")).unwrap();
    assert_eq!(
        members
            .request_join(
                code.secret.expose(),
                iroh::SecretKey::generate().public(),
                "手机",
                &devices,
            )
            .unwrap(),
        JoinCheck::Expired
    );
    assert!(
        members
            .update_profile(
                "bob",
                &OwnerProfileUpdate {
                    display_name: "新名字".to_owned(),
                    email: None,
                }
            )
            .is_err()
    );
}

#[test]
fn profile_updates_follow_the_owner_rules() {
    let dir = tempfile::tempdir().unwrap();
    let members = Members::open(dir.path().join("members.json")).unwrap();
    let mut invited = MemberRecord::for_test("carol");
    invited.display_name = "卡罗尔".to_owned();
    members.invite(invited).unwrap();
    let filled = members
        .update_profile(
            "carol",
            &OwnerProfileUpdate {
                display_name: " 卡罗尔 ".to_owned(),
                email: Some(" carol@example.com ".to_owned()),
            },
        )
        .unwrap();
    assert_eq!(filled.display_name, "卡罗尔");
    assert_eq!(filled.email.as_deref(), Some("carol@example.com"));

    let bad = members.update_profile(
        "carol",
        &OwnerProfileUpdate {
            display_name: String::new(),
            email: None,
        },
    );
    assert!(bad.is_err());
    let clear = members.update_profile(
        "carol",
        &OwnerProfileUpdate {
            display_name: "卡罗尔".to_owned(),
            email: None,
        },
    );
    assert!(clear.is_err(), "邮箱填过以后不能清空");
    let change = members.update_profile(
        "carol",
        &OwnerProfileUpdate {
            display_name: "卡罗尔".to_owned(),
            email: Some("new@example.com".to_owned()),
        },
    );
    assert_eq!(change.unwrap().email.as_deref(), Some("new@example.com"));
}

#[test]
fn username_candidates_come_from_ascii_display_names_only() {
    for (display_name, want) in [
        ("Alice", Some("alice")),
        ("Alice-2_Girl", Some("alice-2_girl")),
        ("Alice!", Some("alice")),
        ("Alice 的 iPhone", None),
        ("张三", None),
        ("123", None),
        ("", None),
    ] {
        assert_eq!(
            username_candidate(display_name).as_deref(),
            want,
            "{display_name}"
        );
    }
    let invite: MemberInvite = serde_json::from_value(serde_json::json!({
        "display_name": "爱丽丝",
        "private_bot": true,
    }))
    .unwrap();
    assert_eq!(
        invite.username, None::<String>,
        "协议里没填用户名时核心生成"
    );
}

#[test]
fn family_usernames_take_the_smallest_free_number() {
    let taken = |name: &str| name == "family1" || name == "family3";
    assert_eq!(family_username(taken), "family2");
    let taken = |name: &str| name == "family1" || name == "family2" || name == "family3";
    assert_eq!(family_username(taken), "family4");
    assert_eq!(family_username(|_| false), "family1");
}
