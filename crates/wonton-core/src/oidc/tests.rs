use super::*;

use serde_json::{Value, json};

use crate::owner::Owner;

#[test]
fn claims_follow_granted_scopes_and_application_capabilities() {
    let owner = Owner {
        username: "owner".into(),
        display_name: "云吞".into(),
        email: Some("owner@wonton.localhost".into()),
    };
    let requested: Vec<String> = ["openid", "profile", "email", "groups", "admin:all"]
        .map(String::from)
        .into();
    let granted = granted_scopes(&requested);
    assert_eq!(granted, ["openid", "profile", "email", "groups"]);
    let role_claim = crate::plugin::manifest::RoleClaim {
        name: "immich_role".into(),
        admin: "admin".into(),
        user: "user".into(),
    };
    let claims = id_token_claims(
        &owner,
        &granted,
        true,
        &["admin".into(), "media".into()],
        Some(&role_claim),
        None,
    );
    assert_eq!(claims["email"], "owner@wonton.internal");
    assert_eq!(claims["email_verified"], true);
    assert_eq!(
        claims["groups"],
        json!(["user", "plugin_admin", "admin", "media"])
    );
    assert_eq!(claims["immich_role"], "admin");
    assert_eq!(claims["name"], "云吞");
    let changed = Owner {
        email: Some("changed@example.com".into()),
        ..owner.clone()
    };
    assert_eq!(
        id_token_claims(
            &changed,
            &granted,
            true,
            &["admin".into(), "media".into()],
            Some(&role_claim),
            None,
        ),
        claims
    );
    let no_email = Owner {
        email: None,
        ..owner
    };
    let claims = id_token_claims(&no_email, &granted, true, &[], Some(&role_claim), None);
    assert_eq!(claims["email"], "owner@wonton.internal");
    assert_eq!(claims["email_verified"], true);

    let member = Owner {
        username: "alice".into(),
        display_name: "Alice".into(),
        email: None,
    };
    let user = id_token_claims(
        &member,
        &granted,
        false,
        &["forged".into()],
        Some(&role_claim),
        None,
    );
    assert_eq!(user["groups"], json!(["user"]));
    assert_eq!(user["immich_role"], "user");
    assert_eq!(user["preferred_username"], "alice");
}

#[test]
fn locale_is_the_persons_own_and_needs_the_profile_scope() {
    let alice = Owner {
        username: "alice".into(),
        display_name: "Alice".into(),
        email: None,
    };
    let profile: Vec<String> = ["openid", "profile"].map(String::from).into();
    let claims = id_token_claims(&alice, &profile, false, &[], None, Some("zh-Hant-TW"));
    assert_eq!(claims["locale"], "zh-Hant-TW", "原样，不收窄");
    let openid: Vec<String> = vec!["openid".to_owned()];
    let claims = id_token_claims(&alice, &openid, false, &[], None, Some("zh-Hant-TW"));
    assert!(claims.get("locale").is_none());
    let claims = id_token_claims(&alice, &profile, false, &[], None, None);
    assert!(claims.get("locale").is_none());
}

#[test]
fn friends_get_their_own_internal_mailbox_and_only_user_capability() {
    let friend = Owner {
        username: "friend-0011".into(),
        display_name: "Bob".into(),
        email: None,
    };
    let granted: Vec<String> = ["openid", "profile", "email", "groups"]
        .map(String::from)
        .into();
    let claims = id_token_claims(
        &friend,
        &granted,
        false,
        &["admin".into(), "owner".into()],
        None,
        None,
    );
    assert_eq!(claims["preferred_username"], "friend-0011");
    assert_eq!(claims["email"], "friend-0011@wonton.internal");
    assert_eq!(claims["email_verified"], true);
    assert_eq!(claims["groups"], json!(["user"]));
    let granted: Vec<String> = ["openid"].map(String::from).into();
    let claims = id_token_claims(&friend, &granted, false, &[], None, None);
    assert!(claims.get("groups").is_none());
    assert!(claims.get("email").is_none());
}

#[test]
fn claims_never_use_family_role_names() {
    let identity = Owner {
        username: "person".into(),
        display_name: "Person".into(),
        email: None,
    };
    let granted = ["openid", "groups"].map(String::from);
    for plugin_admin in [true, false] {
        let claims = id_token_claims(
            &identity,
            &granted,
            plugin_admin,
            &["owner".into(), "member".into(), "friend".into()],
            None,
            None,
        );
        assert_eq!(
            claims["groups"],
            if plugin_admin {
                json!(["user", "plugin_admin", "owner", "member", "friend"])
            } else {
                json!(["user"])
            }
        );
    }
}

/// Hydra v26.2.0 实测的混合文档：授权和登出端点用 public，其余后台端点用 issuer，两边各错一半。
fn mixed_document() -> Value {
    json!({
        "issuer": "http://auth.wonton.internal:8080",
        "authorization_endpoint": "http://auth.wonton.localhost:8080/oauth2/auth?prompt=login",
        "token_endpoint": "http://auth.wonton.localhost:8080/oauth2/token",
        "userinfo_endpoint": "http://auth.wonton.localhost:8080/userinfo",
        "jwks_uri": "http://auth.wonton.internal:8080/.well-known/jwks.json",
        "revocation_endpoint": "http://auth.wonton.internal:8080/oauth2/revoke",
        "end_session_endpoint": "http://auth.wonton.localhost:8080/oauth2/sessions/logout",
        "scopes_supported": ["openid", "email"],
        "claims_supported": ["sub"],
    })
}

#[test]
fn endpoints_are_rewritten_by_who_reaches_them() {
    let mut document = mixed_document();
    rewrite_discovery(
        &mut document,
        "http://auth.wonton.localhost:8080",
        "http://auth.wonton.internal:8080",
    )
    .unwrap();
    let expected = json!({
        "issuer": "http://auth.wonton.internal:8080",
        "authorization_endpoint": "http://auth.wonton.localhost:8080/oauth2/auth?prompt=login",
        "token_endpoint": "http://auth.wonton.internal:8080/oauth2/token",
        "userinfo_endpoint": "http://auth.wonton.internal:8080/userinfo",
        "jwks_uri": "http://auth.wonton.internal:8080/.well-known/jwks.json",
        "revocation_endpoint": "http://auth.wonton.internal:8080/oauth2/revoke",
        "end_session_endpoint": "http://auth.wonton.localhost:8080/oauth2/sessions/logout",
        "scopes_supported": ["openid", "email"],
        "claims_supported": ["sub"],
    });
    assert_eq!(document, expected);
}

#[test]
fn rewriting_also_changes_port_and_leaves_missing_endpoints_alone() {
    let mut document = json!({
        "authorization_endpoint": "http://auth.wonton.localhost/oauth2/auth",
        "token_endpoint": "http://auth.wonton.localhost/oauth2/token",
    });
    rewrite_discovery(
        &mut document,
        "http://auth.wonton.localhost:18480",
        "http://auth.wonton.internal:18480",
    )
    .unwrap();
    assert_eq!(
        document["authorization_endpoint"],
        "http://auth.wonton.localhost:18480/oauth2/auth"
    );
    assert_eq!(
        document["token_endpoint"],
        "http://auth.wonton.internal:18480/oauth2/token"
    );
    assert!(document.get("jwks_uri").is_none());
}

#[test]
fn an_endpoint_that_is_not_an_address_is_a_protocol_error() {
    let mut document = json!({"token_endpoint": "/oauth2/token"});
    let error = rewrite_discovery(&mut document, "http://a:1", "http://b:1").unwrap_err();
    assert!(matches!(error, OidcError::Protocol(_)), "{error}");
}
