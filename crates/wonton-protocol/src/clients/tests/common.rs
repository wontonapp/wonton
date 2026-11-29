//! 共享夹具和断言助手：往返、未知取值落 `Other`，以及多处复用的响应。

use super::*;

/// 双向：JSON 解析成类型，类型再写回同一份 JSON。
pub(super) fn round_trip<T>(value: serde_json::Value, expected: T)
where
    T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let decoded: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(decoded, expected);
    assert_eq!(serde_json::to_value(&decoded).unwrap(), value);
}

/// 只解析：未知取值落到 `Other`。
pub(super) fn parses_as_other<T>(value: serde_json::Value)
where
    T: DeserializeOwned + PartialEq + std::fmt::Debug,
    T: FromOther,
{
    let decoded: T = serde_json::from_value(value).unwrap();
    assert_eq!(decoded, T::other());
}

/// 给每个带 `Other` 的枚举取 `other` 那一个，免得测试里逐个写路径。
pub(super) trait FromOther {
    fn other() -> Self;
}

pub(super) fn password_summary() -> PasswordSummary {
    PasswordSummary {
        id: "pw1".into(),
        label: "家里的 iPad".into(),
        created_by_device: Some("iPad".into()),
        last_viewed_by: vec!["Mac".into()],
        pending: Some(PendingOp::Revoke),
    }
}

pub(super) fn plugin() -> ClientsPlugin {
    ClientsPlugin {
        id: "app.immich.photos".into(),
        label: "Immich".into(),
        lan_url: Some("https://immich.lan.example.test:8483".into()),
        public_url: None,
        entries: vec![
            EntrySwitch {
                kind: EntryKind::Lan,
                enabled: true,
            },
            EntrySwitch {
                kind: EntryKind::Tcp { name: "ssh".into() },
                enabled: false,
            },
        ],
        auth: ClientAuthKind::Credentials,
        guests: true,
        username: Some("owner".into()),
        passwords: vec![password_summary()],
        public_rules: Some(PublicRules {
            mode: PublicRuleMode::Allow,
            paths: vec!["/webhook".into()],
        }),
        blocked: Some(EntryBlock::PublicAccessOff),
        effect: None,
    }
}

pub(super) fn domain() -> DomainSettings {
    DomainSettings {
        suffix: Some("example.test".into()),
        suffix_editable: true,
        home: None,
        tail: None,
        provider: Some("desec".into()),
        credentials_set: true,
        terms_accepted: true,
        certificate: CertificateState::Renewing {
            not_after_ms: 1_800_000_000_000,
            error: "propagation timed out".into(),
        },
        caa: CaaState::Missing,
        caa_record: Some(
            "example.test. CAA 0 issue \"letsencrypt.org; accounturi=https://acme-v02.api.letsencrypt.org/acme/acct/1; validationmethods=dns-01\"".into(),
        ),
        lan_record: LanRecordState::Wrong {
            found: "192.0.2.1".into(),
        },
        lan_target: Some("192.0.2.10".into()),
    }
}

pub(super) fn ingress() -> IngressSettings {
    IngressSettings {
        kind: Some(IngressKind::OwnFrps),
        port: Some(8443),
        server_addr: Some("vps.example.test".into()),
        server_port: Some(7000),
        server_name: Some("frps.example.test".into()),
        ca_pem: Some("PEM".into()),
        token_set: true,
    }
}

pub(super) fn gates() -> PublicSwitchState {
    PublicSwitchState {
        connector: GateState::Done,
        crt_list: GateState::Failed {
            detail: "entry 没在运行".into(),
        },
        core: GateState::Unknown,
    }
}

pub(super) fn status() -> ClientsStatus {
    ClientsStatus {
        core_in_container: true,
        domain: domain(),
        ingress: ingress(),
        public_access: PublicAccess { enabled: false },
        gates: gates(),
        self_probe: ProbeResult::ConnectorDown,
        public_reach: PublicReach::PublicAccessOff,
        public_now: vec![PublicItem {
            plugin_id: "app.n8n".into(),
            label: "n8n".into(),
            rules: Some(PublicRules {
                mode: PublicRuleMode::Deny,
                paths: vec!["/rest/login".into()],
            }),
            guest_links: vec!["聚会".into()],
        }],
        bans: vec![Ban {
            source: "2001:db8::/64".into(),
            since_ms: 1,
            until_ms: 2,
            failures: 10,
        }],
        pending: vec![PendingChange {
            kind: PendingChangeKind::CredentialRotate,
            plugin_id: Some("app.immich.photos".into()),
            detail: None,
        }],
    }
}

pub(super) fn password() -> ClientsPassword {
    ClientsPassword {
        plugin_id: "app.immich.photos".into(),
        password: Some("pw1".into()),
        value: Some(PasswordValue {
            username: "owner".into(),
            password: SecretString::new("SECRET"),
        }),
        problem: None,
    }
}

macro_rules! from_other {
    ($($type:ty => $variant:expr),* $(,)?) => {$(
        impl FromOther for $type {
            fn other() -> Self {
                $variant
            }
        }
    )*};
}

from_other! {
    EntryKind => EntryKind::Other,
    ClientAuthKind => ClientAuthKind::Other,
    EntryBlock => EntryBlock::Other,
    PublicRuleMode => PublicRuleMode::Other,
    PendingOp => PendingOp::Other,
    CertificateState => CertificateState::Other,
    CaaState => CaaState::Other,
    LanRecordState => LanRecordState::Other,
    IngressKind => IngressKind::Other,
    GateState => GateState::Other,
    PublicReach => PublicReach::Other,
    ProbeResult => ProbeResult::Other,
    PendingChangeKind => PendingChangeKind::Other,
    ClientsFailure => ClientsFailure::Other,
    ClientsState => ClientsState::Other,
}
