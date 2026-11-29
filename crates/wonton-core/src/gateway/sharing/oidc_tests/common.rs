//! 夹具：带好友分享的临时网关和挑战请求。

use std::sync::Arc;

use axum::body::Body;
use wonton_protocol::{ShareGrantUpdate, ShareRecipient};

use super::super::*;
use crate::friends::Friends;
use crate::gateway::sharing::Sharing;
use crate::gateway::tests::{Harness, TOKEN, owner};
use crate::shares::Shares;

pub(super) fn peer() -> SharePeer {
    SharePeer {
        user_id: "@bob:example.org".into(),
        generation: 7,
    }
}

pub(super) fn permits(generation: u64) -> Vec<crate::shares::GrantPermit> {
    vec![crate::shares::GrantPermit {
        grant_id: "share-1".into(),
        generation,
    }]
}

pub(super) struct Fixture {
    pub(super) gateway: Arc<Gateway>,
    pub(super) sharing: Arc<Sharing>,
    pub(super) peer: SharePeer,
    pub(super) grant: String,
    pub(super) _harness: Harness,
}

impl Fixture {
    pub(super) async fn new(hydra: Option<crate::oidc::Hydra>) -> Self {
        let harness = Harness::start(None).await;
        let mut manifest = crate::plugin::PluginPackage::manifest_of(
            crate::gateway::tests::WHOAMI,
            &crate::plugin::languages::Languages::default(),
        )
        .unwrap();
        let webui = manifest.webui.as_mut().unwrap();
        webui.sso = crate::plugin::manifest::Sso::Oidc;
        webui.oidc = Some(crate::plugin::manifest::OidcClient {
            redirect_paths: vec!["/callback".into()],
            post_logout_paths: Vec::new(),
            token_endpoint_auth_method: Default::default(),
            admin_groups: vec!["admin".into()],
            role_claim: None,
        });
        harness.manager.register_for_test(
            manifest,
            crate::plugin::PluginStatus::Running,
            Some(harness.upstream.to_string()),
        );
        let friends = Arc::new(Friends::open(harness.data_dir.join("oidc-friends.json")).unwrap());
        let friend = friends
            .accept("@bob:example.org", Some("Bob"), 1, |_| false)
            .unwrap();
        let roles = Arc::new(crate::roles::Roles::initial_for_test());
        let shares = Arc::new(
            Shares::with_clock(
                harness.data_dir.join("oidc-shares.json"),
                friends.clone(),
                roles,
                Arc::new(|| 1),
            )
            .unwrap(),
        );
        let offer = crate::shares::PluginOffer {
            plugin_id: "app.whoami".into(),
            installed: true,
            has_webui: true,
            per_user_accounts: false,
        };
        let grant = shares
            .create(
                &ShareGrantUpdate {
                    plugin_id: offer.plugin_id.clone(),
                    recipient: ShareRecipient::Friend {
                        user_id: friend.user_id.clone(),
                    },
                    expires_at_ms: None,
                    acknowledge_risk: true,
                },
                &offer,
            )
            .unwrap();
        let identity =
            Arc::new(crate::share_identity::IdentityVerifier::new(Arc::new(|_| None)).unwrap());
        let sharing = Arc::new(Sharing::new(friends, shares, identity));
        let gateway = Gateway::new(
            crate::config::PublicUrls {
                scheme: "http".into(),
                base_domain: "wonton.localhost".into(),
                port: 80,
            },
            crate::owner::OwnerStore::for_test(&harness.data_dir, &owner()),
            TOKEN.into(),
            harness.members.clone(),
            harness.manager.clone(),
            hydra.map(|h| (h, "http://127.0.0.1:1".into())),
            harness.http.clone(),
            harness.tunnel.clone(),
        )
        .with_sharing(Some(sharing.clone()));
        Self {
            gateway: Arc::new(gateway),
            sharing,
            peer: SharePeer {
                user_id: friend.user_id,
                generation: friend.access_generation,
            },
            grant: grant.id,
            _harness: harness,
        }
    }

    pub(super) fn request(&self) -> Request {
        let mut req = Request::builder()
            .uri("/_wonton/oidc/login?login_challenge=x")
            .header(
                "cookie",
                format!(
                    "{}={}",
                    crate::gateway::CORE_COOKIE,
                    self.gateway.sessions.create_core(&Person::owner("owner"))
                ),
            )
            .body(Body::empty())
            .unwrap();
        req.extensions_mut().insert(self.peer.clone());
        req
    }
}
