//! 动作的域和类型 tag，整组动作经 `Action` 往返；未知入口类型在 `set_entry` 里落 `Other`。

use super::*;

#[test]
fn clients_actions_round_trip_inside_actions() {
    let actions = [
        ClientsAction::Refresh,
        ClientsAction::SetEntry {
            id: "app.immich.photos".into(),
            kind: EntryKind::Public,
            enabled: true,
        },
        ClientsAction::SetEntry {
            id: "app.immich.photos".into(),
            kind: EntryKind::Other,
            enabled: false,
        },
        ClientsAction::RefreshDomain,
        ClientsAction::CancelDomain,
        ClientsAction::SelectDomainProvider {
            code: Some("desec".into()),
        },
        ClientsAction::SaveDomain {
            suffix: Some("example.test".into()),
            provider: Some("desec".into()),
            credentials: vec![CredentialEntry {
                name: "DESEC_TOKEN".into(),
                value: SecretString::new("SECRET"),
            }],
            other_credentials: String::new(),
            accept_terms: true,
        },
        ClientsAction::RetryCertificate,
        ClientsAction::DismissDomainProblem,
        ClientsAction::SaveIngress {
            request: PutIngressRequest::OurRelay {},
        },
        ClientsAction::SetPublicAccess { enabled: false },
        ClientsAction::RefreshGuests {
            id: "app.scribble".into(),
        },
        ClientsAction::CreateGuest {
            id: "app.scribble".into(),
            label: "聚会".into(),
            ttl_seconds: GUEST_TTL_DEFAULT,
            path: Some("/room".into()),
        },
        ClientsAction::GetGuest {
            id: "app.scribble".into(),
            guest: "g1".into(),
        },
        ClientsAction::RevokeGuest {
            id: "app.scribble".into(),
            guest: "g1".into(),
        },
        ClientsAction::RefreshStatus,
        ClientsAction::CreatePassword {
            id: "app.immich.photos".into(),
            request: NewPasswordRequest {
                label: "家里的 iPad".into(),
            },
        },
        ClientsAction::GetPassword {
            id: "app.immich.photos".into(),
            password: "pw1".into(),
        },
        ClientsAction::RevokePassword {
            id: "app.immich.photos".into(),
            password: "pw1".into(),
        },
        ClientsAction::Unban {
            source: "2001:db8::/64".into(),
        },
        ClientsAction::DnsProviders,
    ];

    for action in actions {
        let action = Action::Clients { action };
        round_trip(serde_json::to_value(&action).unwrap(), action);
    }
}

#[test]
fn clients_actions_use_the_clients_domain_and_type_tags() {
    assert_eq!(
        serde_json::to_value(Action::Clients {
            action: ClientsAction::Refresh,
        })
        .unwrap(),
        json!({"domain": "clients", "action": {"type": "refresh"}})
    );
    assert_eq!(
        serde_json::to_value(Action::Clients {
            action: ClientsAction::SetPublicAccess { enabled: true },
        })
        .unwrap(),
        json!({"domain": "clients", "action": {"type": "set_public_access", "enabled": true}})
    );
    assert_eq!(
        serde_json::to_value(Action::Clients {
            action: ClientsAction::RevokeGuest {
                id: "app.scribble".into(),
                guest: "g1".into(),
            },
        })
        .unwrap(),
        json!({
            "domain": "clients",
            "action": {"type": "revoke_guest", "id": "app.scribble", "guest": "g1"},
        })
    );
}

#[test]
fn unknown_entry_kind_inside_set_entry_is_other() {
    let action: Action = serde_json::from_value(json!({
        "domain": "clients",
        "action": {
            "type": "set_entry", "id": "app.immich.photos",
            "kind": {"kind": "future"}, "enabled": false,
        },
    }))
    .unwrap();
    assert_eq!(
        action,
        Action::Clients {
            action: ClientsAction::SetEntry {
                id: "app.immich.photos".into(),
                kind: EntryKind::Other,
                enabled: false,
            },
        }
    );
}
