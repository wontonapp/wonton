use std::collections::BTreeMap;

use serde_json::json;

use super::*;
use crate::{BotRef, MediaHandle};

#[test]
fn the_profile_field_has_a_stable_wire_format() {
    let value = json!({"states": {
        "idle": {"url": "mxc://h/a", "mimetype": "video/mp4", "w": 480, "h": 480, "size": 1000,
                 "duration_ms": 3000, "poster": "mxc://h/p"},
        "dancing": {"url": "mxc://h/b", "mimetype": "image/png", "w": 64, "h": 64, "size": 10},
    }});
    let avatars: StateAvatars = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&avatars).unwrap(), value);
    assert_eq!(
        avatars.for_state(BotActivity::Waiting).unwrap().url,
        "mxc://h/a"
    );
}

#[test]
fn a_state_without_media_falls_back_to_idle_then_nothing() {
    let empty = StateAvatars::default();
    assert!(empty.for_state(BotActivity::Idle).is_none());
    assert!(empty.for_state(BotActivity::Working).is_none());
}

#[test]
fn a_newer_core_does_not_break_the_report() {
    let report: BotActivityReport = serde_json::from_value(json!({
        "rev": 3, "future": true,
        "bots": [{"plugin_id": "a.b", "user_id": "@b:h", "running": true, "gpu": 1,
                  "model_requests": 1, "tool_calls": 0, "waiting": 0, "profile_rev": 2}],
    }))
    .unwrap();
    assert_eq!(report.bots[0].model_requests, 1);
}

#[test]
fn reports_keep_named_bots_without_inventing_missing_names() {
    let report: BotActivityReport = serde_json::from_value(json!({
        "rev": 4,
        "bots": [
            {"plugin_id": "a.b", "user_id": "@b:h", "running": true,
             "model_requests": 1, "tool_calls": 0, "waiting": 0, "profile_rev": 2},
            {"plugin_id": "a.b", "bot": "alice", "user_id": "@b-alice:h", "running": true,
             "model_requests": 0, "tool_calls": 2, "waiting": 1, "profile_rev": 3, "future": true},
        ],
    }))
    .unwrap();
    assert_eq!(report.bots[0].plugin_id, "a.b");
    assert_eq!(report.bots[0].bot, None);
    assert_eq!(report.bots[1].plugin_id, "a.b");
    assert_eq!(report.bots[1].bot.as_deref(), Some("alice"));
    assert_eq!(report.bots[1].tool_calls, 2);
    let encoded = serde_json::to_value(&report).unwrap();
    assert_eq!(encoded["bots"][0]["plugin_id"], "a.b");
    assert!(encoded["bots"][0].get("bot").is_none());
    assert_eq!(encoded["bots"][1]["bot"], "alice");
}

#[test]
fn an_update_names_only_what_changes() {
    let update = BotProfileUpdate {
        name: Some("小云".into()),
        avatar: None,
        states: BTreeMap::from([
            (
                BotActivity::Working,
                AvatarChange::Set {
                    url: "mxc://h/t".into(),
                    poster: None,
                },
            ),
            (BotActivity::Offline, AvatarChange::Clear),
        ]),
        cloud: None,
    };
    let value = serde_json::to_value(&update).unwrap();
    assert_eq!(
        value,
        json!({"name": "小云", "states": {
            "working": {"action": "set", "url": "mxc://h/t"},
            "offline": {"action": "clear"},
        }})
    );
    assert_eq!(
        serde_json::from_value::<BotProfileUpdate>(value).unwrap(),
        update
    );
}

#[test]
fn a_name_is_one_short_line() {
    assert_eq!(check_bot_name("小云"), Ok(()));
    assert_eq!(check_bot_name(""), Err(BotNameProblem::Empty));
    assert_eq!(
        check_bot_name("a\nb"),
        Err(BotNameProblem::ControlCharacters)
    );
    let long = "云".repeat(MAX_BOT_NAME_CHARS + 1);
    assert_eq!(check_bot_name(&long), Err(BotNameProblem::TooLong));
}

#[test]
fn unknown_activity_shows_no_state_avatar() {
    let image = |url: &str| AvatarImage {
        media: MediaHandle { token: url.into() },
        kind: AvatarKind::Video,
        width: Some(480),
        height: Some(480),
        poster: None,
    };
    let mut bot = BotView {
        shared: false,
        danger: None,
        chat: Default::default(),
        availability: Default::default(),
        user_id: "@b:h".into(),
        bot: BotRef {
            plugin_id: "a.b".into(),
            bot: "default".into(),
        },
        web: None,
        web_page: None,
        name: "B".into(),
        avatar: None,
        state_avatars: vec![StateAvatar {
            state: BotActivity::Idle,
            image: image("idle"),
        }],
        activity: None,
        saving: false,
        problem: None,
        cloud: None,
        custom_media: false,
        face: None,
    };
    assert!(bot.current_state_avatar().is_none());
    bot.activity = Some(BotActivity::Working);
    assert_eq!(
        bot.current_state_avatar().unwrap().media.token,
        "idle",
        "没设的状态用待机的"
    );
}

#[test]
fn chat_availability_has_a_stable_wire_format() {
    let unavailable = BotChatAvailability::Unavailable {
        reason: BotChatUnavailable::GrantNotActive,
    };
    assert_eq!(
        serde_json::to_value(unavailable).unwrap(),
        json!({"state": "unavailable", "reason": "grant_not_active"})
    );
    assert_eq!(
        serde_json::from_value::<BotChatAvailability>(json!({"state": "future"})).unwrap(),
        BotChatAvailability::Unknown
    );
    assert_eq!(
        serde_json::from_value::<BotChatAvailability>(
            json!({"state": "unavailable", "reason": "future"})
        )
        .unwrap(),
        BotChatAvailability::Unavailable {
            reason: BotChatUnavailable::Other
        }
    );
}

/// 老 App 读不到云朵时，两个新字段缺着也要能收。
#[test]
fn an_old_bot_view_without_the_cloud_fields_still_reads() {
    let bot = BotView {
        shared: false,
        danger: None,
        chat: Default::default(),
        availability: Default::default(),
        user_id: "@b:h".into(),
        bot: BotRef {
            plugin_id: "a.b".into(),
            bot: "default".into(),
        },
        web: None,
        web_page: None,
        name: "B".into(),
        avatar: None,
        state_avatars: Vec::new(),
        activity: None,
        saving: false,
        problem: None,
        cloud: Some(crate::BotCloud {
            body: "#C8DBE9".into(),
            face: "builtin:face/smile".into(),
            headdress: None,
        }),
        custom_media: false,
        face: Some("builtin:face/smile".into()),
    };
    let mut value = serde_json::to_value(&bot).unwrap();
    let fields = value.as_object_mut().unwrap();
    for field in ["cloud", "custom_media", "face"] {
        fields.remove(field);
    }
    let old: BotView = serde_json::from_value(value).unwrap();
    assert_eq!(old.cloud, None);
    assert!(!old.custom_media);
    assert_eq!(old.face, None);
}

/// 两个新状态的键和顺序都钉在 ADR-0126 的状态表上；旧 App 忽略多出来的两个键。
#[test]
fn thinking_and_error_have_stable_state_keys() {
    assert_eq!(
        BotActivity::ALL,
        [
            BotActivity::Idle,
            BotActivity::Thinking,
            BotActivity::Working,
            BotActivity::Waiting,
            BotActivity::Error,
            BotActivity::Offline,
        ]
    );
    assert_eq!(BotActivity::Thinking.key(), "thinking");
    assert_eq!(BotActivity::Error.key(), "error");
    assert_eq!(
        BotActivity::from_key("thinking"),
        Some(BotActivity::Thinking)
    );
    assert_eq!(BotActivity::from_key("error"), Some(BotActivity::Error));
}
