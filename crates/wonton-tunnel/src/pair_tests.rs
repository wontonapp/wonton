use url::Url;

use iroh::SecretKey;
use wonton_protocol::{
    AdminScope, AiLevel, AppScope, Gate, JoinOutcome, Permissions, RoleDef, RoleTemplate,
};

use super::*;

fn code() -> PairingCode {
    PairingCode {
        server_id: SecretKey::generate().public(),
        relays: vec![crate::relays::RelayView {
            url: "https://relay.example.com/".parse().unwrap(),
            token: Some(crate::relays::RelayToken::new("tok")),
            quic_port: None,
            tier: 0,
        }],
        direct_addrs: vec![
            "192.168.1.20:18482".parse().unwrap(),
            "[fd00::20]:18482".parse().unwrap(),
        ],
        base_domain: "wonton.localhost".to_owned(),
        core_url: Url::parse("http://wonton.localhost:18480/").unwrap(),
        secret: PairingSecret::from_bytes([0xab; SECRET_LEN]),
    }
}

#[test]
fn a_code_survives_its_own_uri() {
    let code = code();
    let uri = code.to_uri();
    assert!(uri.starts_with("wonton://pair?v=0&"), "{uri}");
    assert_eq!(PairingCode::parse(&uri).unwrap(), code);
    // 二维码扫出来的文字常带首尾空白。
    assert_eq!(PairingCode::parse(&format!(" {uri}\n")).unwrap(), code);
}

/// 带尾点的中继地址解析成不带的：同一个中继在码里、表里、状态里只有一个写法（#200）。
#[test]
fn a_dotted_relay_url_parses_to_the_canonical_spelling() {
    let mut dotted = code();
    dotted.relays[0].url = "https://relay.example.com./".parse().unwrap();
    let parsed = PairingCode::parse(&dotted.to_uri()).unwrap();
    assert_eq!(parsed.relays[0].url.as_str(), "https://relay.example.com/");
    assert!(parsed.relays[0].validate().is_ok());
    // 直连地址和其余字段不跟规范。
    assert_eq!(parsed.direct_addrs, dotted.direct_addrs);
    assert_eq!(parsed.secret, dotted.secret);
}

#[test]
fn other_qr_codes_and_newer_formats_are_told_apart() {
    for text in ["https://example.com/", "hello", "wonton://chat?v=0"] {
        assert_eq!(
            PairingCode::parse(text),
            Err(InvalidCode::NotPairingCode),
            "{text}"
        );
    }
    let newer = code().to_uri().replace("v=0", "v=1");
    assert_eq!(
        PairingCode::parse(&newer),
        Err(InvalidCode::UnsupportedVersion("1".to_owned()))
    );
}

#[test]
fn a_code_needs_an_address_a_valid_secret_and_a_core_under_the_domain() {
    let uri = code().to_uri();
    let without = |param: &str| {
        let mut url = Url::parse(&uri).unwrap();
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(key, _)| !param.split(',').any(|p| p == key))
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        url.query_pairs_mut().clear().extend_pairs(pairs);
        url.to_string()
    };
    for broken in [
        without("relays,addr"),
        without("secret"),
        without("core"),
        uri.replace("secret=abab", "secret=ABAB"),
        uri.replace("wonton.localhost%3A18480", "evil.example%3A18480"),
    ] {
        assert!(
            matches!(
                PairingCode::parse(&broken),
                Err(InvalidCode::Malformed { .. })
            ),
            "{broken}"
        );
    }
}

#[test]
fn debug_hides_the_secret() {
    let code = code();
    let debug = format!("{code:?}");
    assert!(!debug.contains(code.secret.expose()), "{debug}");
    let request = PairRequest::Pair {
        secret: code.secret.clone(),
        device_name: "phone".to_owned(),
    };
    assert!(!format!("{request:?}").contains(code.secret.expose()));
}

/// 两端各自编译，消息的 JSON 形状就是契约。
#[test]
fn messages_have_the_documented_json_shape() {
    let request = PairRequest::Pair {
        secret: PairingSecret::from_bytes([1; SECRET_LEN]),
        device_name: "Alice 的 iPhone".to_owned(),
    };
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        serde_json::json!({
            "type": "pair",
            "secret": "01010101010101010101010101010101",
            "device_name": "Alice 的 iPhone",
        })
    );
    assert_eq!(
        serde_json::to_value(PairResponse::Paired).unwrap(),
        serde_json::json!({"result": "paired"})
    );
    let rejected: PairResponse = serde_json::from_value(serde_json::json!({
        "result": "rejected", "reason": "expired", "message": "码过期了",
    }))
    .unwrap();
    assert_eq!(
        rejected,
        PairResponse::Rejected {
            reason: RejectReason::Expired,
            message: "码过期了".to_owned(),
        }
    );
    let newer: PairResponse = serde_json::from_value(serde_json::json!({
        "result": "rejected", "reason": "something_new", "message": "…",
    }))
    .unwrap();
    assert!(matches!(
        newer,
        PairResponse::Rejected {
            reason: RejectReason::Other,
            ..
        }
    ));
}

/// 加入别人家的码：三种结果都过线，等批的时候带角色，另外两种不带。
#[test]
fn joining_replies_carry_the_outcome_and_the_role_only_while_pending() {
    let role = RoleDef {
        id: "child".to_owned(),
        name: String::new(),
        template: Some(RoleTemplate::Child),
        permissions: Permissions {
            open_apps: AppScope::Selected {
                plugin_ids: vec!["app.example.notes".to_owned()],
            },
            plugin_admin: AdminScope::NoApps,
            install_apps: Gate::AskAdmin,
            model_settings: false,
            server_settings: false,
            manage_members: false,
            add_friends: Gate::Allow,
            share_apps: false,
            ai: AiLevel::ReadOnly,
            privileged_tools: false,
            private_bot: true,
            shared_bots: false,
            lend_own_bot: false,
        },
        people: 1,
    };
    let pending = PairResponse::Joining {
        outcome: JoinOutcome::Pending,
        role: Some(role.clone()),
        invited_by: Some("Owner".into()),
    };
    let value = serde_json::to_value(&pending).unwrap();
    assert_eq!(value["result"], "joining");
    assert_eq!(value["outcome"], "pending");
    assert_eq!(value["role"]["id"], "child");
    assert_eq!(value["role"]["name"], "");
    assert_eq!(value["role"]["template"], "child");
    assert_eq!(value["invited_by"], "Owner");
    assert_eq!(
        serde_json::from_value::<PairResponse>(value).unwrap(),
        pending
    );

    for (outcome, wire) in [
        (JoinOutcome::Rejected, "rejected"),
        (JoinOutcome::CodeUsed, "code_used"),
    ] {
        let reply = PairResponse::Joining {
            outcome,
            role: None,
            invited_by: None,
        };
        let value = serde_json::to_value(&reply).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "result": "joining", "outcome": wire, "role": null, "invited_by": null
            })
        );
        assert_eq!(
            serde_json::from_value::<PairResponse>(value).unwrap(),
            reply
        );
    }

    let newer: PairResponse = serde_json::from_value(serde_json::json!({
        "result": "joining", "outcome": "needs_second_opinion", "role": null,
    }))
    .unwrap();
    assert_eq!(
        newer,
        PairResponse::Joining {
            outcome: JoinOutcome::Other,
            role: None,
            invited_by: None,
        }
    );
}
