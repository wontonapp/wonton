//! 路径、请求头和访客上限这些线上约定保持稳定；入口类型映射到路径段。

use super::*;

#[test]
fn entry_kinds_map_to_their_path_segment() {
    assert_eq!(EntryKind::Lan.as_path_segment(), Some("lan"));
    assert_eq!(EntryKind::Public.as_path_segment(), Some("public"));
    assert_eq!(
        EntryKind::Tcp { name: "ssh".into() }.as_path_segment(),
        Some("ssh")
    );
    assert_eq!(EntryKind::Other.as_path_segment(), None);
}

#[test]
fn paths_are_stable() {
    assert_eq!(CLIENTS_HEADER, "X-Wonton-Clients");
    assert_eq!(CLIENTS_ERROR_HEADER, "X-Wonton-Error");
    assert_eq!(clients_path(), "/_wonton/clients");
    assert_eq!(
        clients_entry_path("app.immich.photos", "lan"),
        "/_wonton/clients/app.immich.photos/entries/lan"
    );
    assert_eq!(
        clients_entry_path("app.scribble", "ssh"),
        "/_wonton/clients/app.scribble/entries/ssh"
    );
    assert_eq!(
        clients_passwords_path("app.immich.photos"),
        "/_wonton/clients/app.immich.photos/passwords"
    );
    assert_eq!(
        clients_password_path("app.immich.photos", "pw1"),
        "/_wonton/clients/app.immich.photos/passwords/pw1"
    );
    assert_eq!(clients_domain_path(), "/_wonton/clients/domain");
    assert_eq!(dns_providers_path(), "/_wonton/clients/domain/providers");
    assert_eq!(clients_ingress_path(), "/_wonton/clients/ingress");
    assert_eq!(
        clients_public_access_path(),
        "/_wonton/clients/public-access"
    );
    assert_eq!(
        clients_guests_path("app.scribble"),
        "/_wonton/clients/app.scribble/guests"
    );
    assert_eq!(
        clients_guest_path("app.scribble", "g1"),
        "/_wonton/clients/app.scribble/guests/g1"
    );
    assert_eq!(clients_status_path(), "/_wonton/clients/status");
    assert_eq!(
        clients_ban_path("2001:db8::/64"),
        "/_wonton/clients/bans/2001:db8::/64"
    );
}

#[test]
fn guest_ttl_constants() {
    assert_eq!(GUEST_TTL_DEFAULT, 4 * 60 * 60);
    assert_eq!(GUEST_TTL_MAX, 7 * 24 * 60 * 60);
    assert_eq!(GUEST_LINKS_MAX, 20);
}
