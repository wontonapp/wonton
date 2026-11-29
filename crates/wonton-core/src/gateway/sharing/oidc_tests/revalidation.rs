//! 每个挑战和授权请求都重查当前分享与安装状态；过期的分享起不了也接不了挑战。

use hyper::Method;
use wonton_protocol::{ShareGrantUpdate, ShareRecipient};

use super::super::*;
use super::common::*;

#[tokio::test]
async fn every_challenge_and_auth_request_rechecks_current_share_and_installation() {
    let fixture = Fixture::new(None).await;
    let uri = "/oauth2/auth?client_id=app.whoami&response_type=code"
        .parse()
        .unwrap();
    assert_eq!(
        authorize_auth(&fixture.gateway, &fixture.peer, &Method::GET, &uri)
            .unwrap()
            .as_deref(),
        Some("app.whoami")
    );
    let mut req = fixture.request();
    assert_eq!(
        authorize_challenge(&fixture.gateway, &mut req, "app.whoami")
            .unwrap()
            .unwrap()
            .role,
        Role::Friend
    );
    assert!(req.extensions().get::<AccessGuard>().is_some());
    assert!(authorize_challenge(&fixture.gateway, &mut req, "app.uninstalled").is_err());
    fixture.sharing.shares.revoke(&fixture.grant).unwrap();
    assert!(authorize_challenge(&fixture.gateway, &mut req, "app.whoami").is_err());
    assert!(authorize_auth(&fixture.gateway, &fixture.peer, &Method::GET, &uri).is_err());
    let offer = crate::shares::PluginOffer {
        plugin_id: "app.uninstalled".into(),
        installed: true,
        has_webui: true,
        per_user_accounts: true,
    };
    fixture
        .sharing
        .shares
        .create(
            &ShareGrantUpdate {
                plugin_id: offer.plugin_id.clone(),
                recipient: ShareRecipient::Friend {
                    user_id: fixture.peer.user_id.clone(),
                },
                expires_at_ms: None,
                acknowledge_risk: false,
            },
            &offer,
        )
        .unwrap();
    assert!(authorize_challenge(&fixture.gateway, &mut req, "app.uninstalled").is_err());
    assert_eq!(
        while_active(
            req.extensions().get::<AccessGuard>().cloned(),
            std::future::pending::<()>()
        )
        .await,
        Err(Refusal::ShareRevoked)
    );
}

#[tokio::test]
async fn expired_share_cannot_start_or_accept_an_oidc_challenge() {
    let fixture = Fixture::new(None).await;
    fixture
        .sharing
        .shares
        .update(
            &fixture.grant,
            &ShareGrantUpdate {
                plugin_id: "app.whoami".into(),
                recipient: ShareRecipient::Friend {
                    user_id: fixture.peer.user_id.clone(),
                },
                expires_at_ms: Some(2),
                acknowledge_risk: true,
            },
            &crate::shares::PluginOffer {
                plugin_id: "app.whoami".into(),
                installed: true,
                has_webui: true,
                per_user_accounts: true,
            },
        )
        .unwrap();
    let uri = "/oauth2/auth?client_id=app.whoami&response_type=code"
        .parse()
        .unwrap();
    assert_eq!(
        authorize_auth(&fixture.gateway, &fixture.peer, &Method::GET, &uri),
        Err(Refusal::ShareExpired)
    );
    assert!(authorize_challenge(&fixture.gateway, &mut fixture.request(), "app.whoami").is_err());
}
