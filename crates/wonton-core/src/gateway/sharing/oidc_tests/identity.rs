//! 分享身份只认连接上的好友，不退回主人 Cookie；好友移除后直接拒绝。

use axum::extract::{Query, State};
use hyper::StatusCode;

use crate::gateway::sso;

use super::super::*;
use super::common::*;

#[tokio::test]
async fn share_identity_never_falls_back_to_the_owner_cookie() {
    let fixture = Fixture::new(None).await;
    let mut req = fixture.request();
    assert_eq!(
        person(&fixture.gateway, &req).unwrap().unwrap().role,
        Role::Friend
    );
    req.extensions_mut().remove::<SharePeer>();
    assert_eq!(
        person(&fixture.gateway, &req).unwrap().unwrap().role,
        Role::Owner
    );
    req.extensions_mut().insert(fixture.peer.clone());
    fixture
        .sharing
        .friends
        .remove(&fixture.peer.user_id, 0)
        .unwrap();
    assert!(person(&fixture.gateway, &req).is_err());
    let query = Query::<sso::LoginChallenge>::try_from_uri(req.uri()).unwrap();
    let response = sso::oidc_login(State(fixture.gateway.clone()), query, req).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}
