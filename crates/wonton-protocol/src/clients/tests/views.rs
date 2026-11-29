//! 视图模型整份往返：“客户端”总览和“HTTPS 和域名”页的每个字段都能照原样序列化回去。

use super::*;

fn guest_link() -> GuestLink {
    GuestLink {
        id: "g1".into(),
        label: "聚会".into(),
        expires_at_ms: 3,
        path: Some("/room".into()),
        last_used_at_ms: Some(2),
        url: Some("https://scribble.example.test/_wonton/guest/T".into()),
    }
}

fn provider_preset() -> DnsProviderPreset {
    DnsProviderPreset {
        code: "desec".into(),
        name: "deSEC".into(),
        credential_vars: vec!["DESEC_TOKEN".into()],
        signup_url: Some("https://desec.example.test".into()),
        recommended: true,
    }
}

fn clients_view() -> ClientsViewModel {
    ClientsViewModel {
        state: ClientsState::Ready,
        core_in_container: true,
        plugins: vec![plugin()],
        domain: Some(domain()),
        ingress: Some(ingress()),
        public_access: PublicAccess { enabled: false },
        gates: Some(gates()),
        self_probe: ProbeResult::ConnectorDown,
        public_now: status().public_now,
        public_reach: PublicReach::PublicAccessOff,
        bans: status().bans,
        pending: status().pending,
        password: Some(password()),
        guests: vec![ClientsGuests {
            plugin_id: "app.scribble".into(),
            links: vec![guest_link()],
            problem: None,
        }],
        blocked: vec![ClientsBlocked {
            plugin_id: "app.immich.photos".into(),
            kind: EntryKind::Public,
            reason: EntryBlock::PublicAccessOff,
        }],
        saving: false,
        problem: Some(ClientsProblem {
            kind: ClientsFailure::PublicAccessOff,
            message: "公网访问关着".into(),
        }),
    }
}

fn clients_settings() -> ClientsSettingsViewModel {
    ClientsSettingsViewModel {
        state: ClientsState::Ready,
        core_in_container: true,
        public_access: PublicAccess { enabled: true },
        public_reach: PublicReach::Reachable,
        gates: Some(gates()),
        ingress: Some(ingress()),
        domain: Some(domain()),
        providers: Some(vec![provider_preset()]),
        providers_problem: None,
        can_enable: true,
        open_apps: 1,
        closing: status().public_now,
        bans: status().bans,
        pending: status().pending,
        saving: false,
        problem: None,
    }
}

#[test]
fn clients_view_models_round_trip() {
    round_trip(
        serde_json::to_value(clients_view()).unwrap(),
        clients_view(),
    );
    round_trip(
        serde_json::to_value(clients_settings()).unwrap(),
        clients_settings(),
    );
}

/// “HTTPS 和域名”页整页往返：壳拿到的每个字段都能照原样序列化回去。
#[test]
fn clients_domain_view_model_round_trips() {
    let view = ClientsDomainViewModel {
        state: ClientsDomainState::Failed {
            problem: ClientsProblem {
                kind: ClientsFailure::LanUnavailable,
                message: "no lan address".into(),
            },
        },
        suffix: Some("example.test".into()),
        suffix_editable: true,
        providers: vec![ClientsDomainProvider {
            code: Some("desec".into()),
            name: "deSEC".into(),
            recommended: true,
            signup_url: Some("https://desec.io".into()),
            credential_vars: vec!["DESEC_TOKEN".into()],
        }],
        selected_provider: Some("desec".into()),
        other_provider: false,
        credential_vars: vec!["DESEC_TOKEN".into()],
        credentials_set: true,
        terms_accepted: true,
        certificate: ClientsDomainCertificate {
            state: CertificateState::Expired {
                not_after_ms: 1_700_000_000_000,
                error: "acme: expired".into(),
            },
            retryable: true,
            details: Some("acme: expired".into()),
        },
        caa: CaaState::Mismatch,
        caa_record: Some("example.test. CAA 0 issue \"pebble; accounturi=x\"".into()),
        lan_record: LanRecordState::Wrong {
            found: "198.51.100.7".into(),
        },
        lan_record_name: Some("*.lan.example.test".into()),
        lan_target: Some("192.0.2.10".into()),
        desec: true,
        saving: false,
        problem: None,
    };
    round_trip(serde_json::to_value(&view).unwrap(), view);
}
