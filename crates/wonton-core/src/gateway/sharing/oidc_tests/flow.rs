//! 登录和同意只接受当前被分享的客户端，并复用同一套验证码。

use std::sync::Arc;

use axum::extract::{Query, State};
use hyper::StatusCode;
use serde_json::json;

use crate::gateway::sso;

use super::super::*;
use super::common::*;

async fn hydra_for_friend(
    username: String,
    accepted: Arc<std::sync::Mutex<Vec<serde_json::Value>>>,
) -> crate::oidc::Hydra {
    use axum::{Json, Router, routing::get};
    use std::collections::HashMap;
    let (listener, addr) = crate::gateway::fakes::bind().await;
    let login_accept = accepted.clone();
    let app = Router::new()
        .route("/admin/oauth2/auth/requests/login", get(|Query(q): Query<HashMap<String, String>>| async move {
            Json(json!({"skip": false, "subject": "", "client": {"client_id": q["login_challenge"]}}))
        }))
        .route("/admin/oauth2/auth/requests/login/accept", axum::routing::put(move |Query(q): Query<HashMap<String, String>>, Json(body): Json<serde_json::Value>| {
            let accepted = login_accept.clone();
            async move {
                accepted.lock().unwrap().push(body);
                Json(json!({"redirect_to": format!("http://auth.wonton.localhost/oauth2/auth?client_id={}&login_verifier=login-secret", q["login_challenge"])}))
            }
        }))
        .route("/admin/oauth2/auth/requests/consent", get(move |Query(q): Query<HashMap<String, String>>| {
            let username = username.clone();
            async move { Json(json!({"subject": username, "client": {"client_id": q["consent_challenge"]}, "requested_scope": ["openid", "profile", "groups"]})) }
        }))
        .route("/admin/oauth2/auth/requests/consent/accept", axum::routing::put(move |Query(q): Query<HashMap<String, String>>, Json(body): Json<serde_json::Value>| {
            let accepted = accepted.clone();
            async move {
                accepted.lock().unwrap().push(body);
                Json(json!({"redirect_to": format!("http://auth.wonton.localhost/oauth2/auth?client_id={}&consent_verifier=consent-secret", q["consent_challenge"])}))
            }
        }));
    crate::gateway::fakes::serve(listener, app).await;
    crate::oidc::Hydra::new(
        crate::http::HttpClient::new(),
        &crate::config::OidcProviderConfig {
            admin_url: format!("http://{addr}"),
            public_url: format!("http://{addr}"),
        },
    )
}

async fn callback(fixture: &Fixture, client: &str, consent: bool) -> axum::response::Response {
    let mut req = fixture.request();
    *req.uri_mut() = format!(
        "/_wonton/oidc/{}?{}_challenge={client}",
        if consent { "consent" } else { "login" },
        if consent { "consent" } else { "login" }
    )
    .parse()
    .unwrap();
    if consent {
        let query = Query::<sso::ConsentChallenge>::try_from_uri(req.uri()).unwrap();
        sso::oidc_consent(State(fixture.gateway.clone()), query, req).await
    } else {
        let query = Query::<sso::LoginChallenge>::try_from_uri(req.uri()).unwrap();
        sso::oidc_login(State(fixture.gateway.clone()), query, req).await
    }
}

#[tokio::test]
async fn login_and_consent_accept_only_the_live_shared_client_as_friend() {
    let mut fixture = Fixture::new(None).await;
    let accepted = Arc::new(std::sync::Mutex::new(Vec::new()));
    let username = fixture
        .sharing
        .friends
        .get(&fixture.peer.user_id)
        .unwrap()
        .username;
    let hydra = hydra_for_friend(username.clone(), accepted.clone()).await;
    Arc::get_mut(&mut fixture.gateway).unwrap().hydra = Some(hydra);
    for consent in [false, true] {
        assert_eq!(
            callback(&fixture, "app.other", consent).await.status(),
            StatusCode::FORBIDDEN
        );
    }
    assert!(accepted.lock().unwrap().is_empty());
    assert_eq!(
        callback(&fixture, "app.whoami", false).await.status(),
        StatusCode::SEE_OTHER
    );
    assert_eq!(
        callback(&fixture, "app.whoami", true).await.status(),
        StatusCode::SEE_OTHER
    );
    {
        let accepted = accepted.lock().unwrap();
        assert_eq!(accepted[0]["subject"], username);
        assert_eq!(
            accepted[1]["session"]["id_token"]["preferred_username"],
            username
        );
        assert_eq!(
            accepted[1]["session"]["id_token"]["groups"],
            json!(["user"])
        );
    }
    let uri = "/oauth2/auth?client_id=app.whoami&consent_verifier=consent-secret"
        .parse()
        .unwrap();
    assert!(authorize_auth(&fixture.gateway, &fixture.peer, &Method::GET, &uri).is_ok());
    let other = SharePeer {
        user_id: "@alice:example.org".into(),
        generation: fixture.peer.generation,
    };
    assert!(authorize_auth(&fixture.gateway, &other, &Method::GET, &uri).is_err());
    consume_auth(&fixture.gateway, &fixture.peer, &Method::GET, &uri).unwrap();
    assert!(consume_auth(&fixture.gateway, &fixture.peer, &Method::GET, &uri).is_err());
    fixture.sharing.shares.revoke(&fixture.grant).unwrap();
    for consent in [false, true] {
        assert_eq!(
            callback(&fixture, "app.whoami", consent).await.status(),
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(accepted.lock().unwrap().len(), 2);
}
