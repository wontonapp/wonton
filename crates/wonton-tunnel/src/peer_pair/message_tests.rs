use super::fixtures::{certificate, identity};
use super::*;

/// 两端各自编译，消息的 JSON 形状就是契约。
#[test]
fn messages_have_the_documented_json_shape() {
    let scan = PeerMessage::Scan {
        token: PeerPairToken::from_bytes([1; TOKEN_LEN]),
        identity: identity(),
    };
    assert_eq!(
        serde_json::to_value(&scan).unwrap(),
        serde_json::json!({
            "type": "scan",
            "token": "01010101010101010101010101010101",
            "server_name": "abc.wonton.internal",
            "owner_user_id": "@alice:abc.wonton.internal",
            "owner_display_name": "Alice",
            "relays": ["https://relay.example.com./"],
            "addrs": ["192.168.1.20:18482"],
        })
    );
    assert_eq!(
        serde_json::to_value(PeerMessage::Outcome).unwrap(),
        serde_json::json!({"type": "outcome"})
    );
    let decision = PeerMessage::Decision {
        approved: true,
        identity: identity(),
    };
    assert_eq!(serde_json::to_value(&decision).unwrap()["type"], "decision");
    assert_eq!(
        serde_json::to_value(&PeerMessage::Removed {
            server_name: "abc.wonton.internal".to_owned(),
        })
        .unwrap(),
        serde_json::json!({"type": "removed", "server_name": "abc.wonton.internal"})
    );
    let reply: PeerReply = serde_json::from_value(serde_json::json!({
        "result": "awaiting_approval",
        "server_name": "def.wonton.internal",
        "owner_user_id": "@alex:def.wonton.internal",
        "owner_display_name": "Alex",
        "relays": [],
        "addrs": [],
    }))
    .unwrap();
    assert_eq!(
        reply,
        PeerReply::AwaitingApproval {
            identity: PeerIdentity {
                server_name: "def.wonton.internal".to_owned(),
                owner_user_id: "@alex:def.wonton.internal".to_owned(),
                owner_display_name: "Alex".to_owned(),
                relays: Vec::new(),
                addrs: Vec::new(),
            }
        }
    );
    for (reply, expected) in [
        (PeerReply::Pending, serde_json::json!({"result": "pending"})),
        (
            PeerReply::Declined,
            serde_json::json!({"result": "declined"}),
        ),
        (
            PeerReply::UnknownRequest,
            serde_json::json!({"result": "unknown_request"}),
        ),
        (PeerReply::Ok, serde_json::json!({"result": "ok"})),
    ] {
        assert_eq!(serde_json::to_value(&reply).unwrap(), expected);
    }
    let approved: PeerReply = serde_json::from_value(serde_json::json!({
        "result": "approved",
        "server_name": "def.wonton.internal",
        "owner_user_id": "@alex:def.wonton.internal",
        "owner_display_name": "Alex",
        "relays": [],
        "addrs": [],
    }))
    .unwrap();
    assert!(matches!(approved, PeerReply::Approved { .. }));
    let error: PeerReply = serde_json::from_value(serde_json::json!({
        "result": "error", "reason": "code_revoked", "message": "码作废了",
    }))
    .unwrap();
    assert!(matches!(
        error,
        PeerReply::Error {
            reason: PeerRejectReason::CodeRevoked,
            ..
        }
    ));
    let newer: PeerReply = serde_json::from_value(serde_json::json!({
        "result": "error", "reason": "something_new", "message": "…",
    }))
    .unwrap();
    assert!(matches!(
        newer,
        PeerReply::Error {
            reason: PeerRejectReason::Other,
            ..
        }
    ));
}

/// 契约：证书消息经 JSON 往返不丢字段；缺 `ack` 的按不是回执读。
#[test]
fn certificate_messages_survive_json() {
    let certificate = certificate();
    let message = PeerMessage::Certificate {
        certificate: certificate.clone(),
        ack: true,
    };
    let json = serde_json::to_value(&message).unwrap();
    assert_eq!(json["type"], "certificate");
    assert_eq!(json["der"], certificate.der);
    assert_eq!(json["spki_sha256"], certificate.spki_sha256);
    assert_eq!(json["ack"], true);
    assert_eq!(
        serde_json::from_value::<PeerMessage>(json).unwrap(),
        message
    );
    let without_ack: PeerMessage = serde_json::from_value(serde_json::json!({
        "type": "certificate",
        "der": certificate.der,
        "spki_sha256": certificate.spki_sha256,
    }))
    .unwrap();
    assert_eq!(
        without_ack,
        PeerMessage::Certificate {
            certificate,
            ack: false,
        }
    );
}
