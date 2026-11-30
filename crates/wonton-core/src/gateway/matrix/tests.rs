//! Matrix 网关的契约：登录令牌字段、只转发客户端接口、路径判断。

use hyper::StatusCode;

use super::super::{pages, proxy};
use super::errors::KIND_UNAVAILABLE;
use super::forward::matrix_forward_error;
use super::paths::{is_ambiguous, is_client_api};

#[test]
fn forward_failures_keep_their_own_status_and_kind() {
    for (error, status, kind) in [
        (
            proxy::ForwardError::Unreachable("连不上".into()),
            StatusCode::SERVICE_UNAVAILABLE,
            KIND_UNAVAILABLE,
        ),
        (
            proxy::ForwardError::HeaderTimeout,
            StatusCode::GATEWAY_TIMEOUT,
            "upstream_timeout",
        ),
    ] {
        let response = matrix_forward_error(error);
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()[pages::ERROR_HEADER], kind);
    }
}

use super::*;

/// 契约：App 那一路按 ADR-0009 写的字段名解析响应。
#[test]
fn login_token_fields_match_the_documented_contract() {
    let token = LoginToken {
        homeserver_url: "http://matrix.wonton.localhost:18480".into(),
        server_name: "wonton.localhost".into(),
        user_id: "@owner:wonton.localhost".into(),
        login_type: "org.matrix.login.jwt".into(),
        token: "eyJ…".into(),
        expires_in: 120,
    };
    let value = serde_json::to_value(&token).unwrap();
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "expires_in",
            "homeserver_url",
            "login_type",
            "server_name",
            "token",
            "user_id"
        ]
    );
    assert_eq!(serde_json::from_value::<LoginToken>(value).unwrap(), token);
}

/// 联邦接口不转发（ADR-0050）：联邦只经隧道进来，网关这边从来不该有。
#[test]
fn federation_paths_are_not_forwarded() {
    for path in [
        "/_matrix/federation/v1/send/1",
        "/_matrix/federation/",
        "/_matrix/key/v2/server",
        "/_matrix/key/",
        "/_synapse/admin/v1/users",
    ] {
        assert!(!is_client_api(path), "{path} 不该被转发");
    }
}

#[test]
fn paths_that_upstream_could_read_differently_are_refused() {
    for path in [
        "/_matrix/client/../../_synapse/admin/v1/users",
        "/_matrix/client/./v3/sync",
        "/_matrix/client/%2e%2e/%2E%2E/_synapse/admin",
        "/_matrix/client/.%2e/_synapse/admin",
        "/_matrix/client/%2e/v3/sync",
        "/_matrix/client\\..\\_synapse",
    ] {
        assert!(is_ambiguous(path), "{path}");
    }
    for path in [
        "/_matrix/client/v3/rooms/!abc:wonton.localhost/send/m.room.message/1",
        "/_matrix/client/v3/profile/@a.b:wonton.localhost/displayname",
        "/_matrix/media/v3/download/wonton.localhost/abc",
        // Megolm 会话 ID 里的 `/` 由 ruma 编成 %2F：按会话取密钥备份必须放行。
        "/_matrix/client/v3/room_keys/keys/!r:x/ab%2Fcd%2fef",
        "/_matrix/client/v3/x%5Cy",
        "/_matrix/client/v3/a..b/.c./%252e%252e",
        "/_matrix/client/v3/50%/%zz",
    ] {
        assert!(!is_ambiguous(path), "{path}");
    }
}

#[test]
fn only_client_and_media_apis_are_forwarded() {
    for path in [
        "/_matrix/client/versions",
        "/_matrix/client/v3/login",
        "/_matrix/media/v3/download/x/y",
    ] {
        assert!(is_client_api(path), "{path}");
    }
    for path in [
        "/_matrix/federation/v1/version",
        "/_matrix/key/v2/server",
        "/_synapse/admin/v1/register",
        "/_matrix/clientx",
        "/",
    ] {
        assert!(!is_client_api(path), "{path}");
    }
}
