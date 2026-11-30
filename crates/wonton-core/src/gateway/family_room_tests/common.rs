//! 夹具：接假 Tuwunel 的网关，和邀请、批准、建群、重试的调用。

use std::collections::BTreeSet;
use std::sync::Arc;

use hyper::{Method, StatusCode};
use iroh::SecretKey;
use serde_json::{Value, json};
use wonton_protocol::{FAMILY_ROOM_EVENT, FAMILY_ROOM_SYNC_PATH};

use crate::gateway::family_tests::{bearer, send_as};
use crate::gateway::tests::{CORE, Harness, Reply, TOKEN};
use crate::gateway::{Gateway, router};
use crate::http::HttpClient;
use crate::matrix::{Matrix, fake};
use crate::members::{JoinCheck, MemberRecord, Members};
use crate::roles::Roles;

pub(super) struct Family {
    pub(super) gateway: Arc<Gateway>,
    pub(super) app: axum::Router,
    pub(super) matrix: Arc<Matrix>,
    pub(super) fake: fake::Fake,
    harness: Harness,
}

impl Family {
    pub(super) async fn start() -> Self {
        let harness = Harness::start(None).await;
        let (fake, config) = fake::start().await;
        let matrix = Arc::new(
            Matrix::connect(&config, &harness.data_dir, HttpClient::new())
                .await
                .unwrap(),
        );
        let gateway = Arc::new(Self::gateway(
            &harness,
            matrix.clone(),
            harness.members.clone(),
            harness.roles.clone(),
        ));
        Self {
            app: router(gateway.clone()),
            gateway,
            matrix,
            fake,
            harness,
        }
    }

    fn gateway(
        h: &Harness,
        matrix: Arc<Matrix>,
        members: Arc<Members>,
        roles: Arc<Roles>,
    ) -> Gateway {
        Gateway::new(
            h.gateway.public.clone(),
            h.gateway.owner.clone(),
            TOKEN.to_owned(),
            members,
            h.manager.clone(),
            None,
            h.http.clone(),
            h.tunnel.clone(),
        )
        .with_matrix(Some(matrix))
        .with_roles(roles)
    }

    pub(super) async fn call(&self, method: Method, path: &str, body: Value) -> Reply {
        send_as(
            &self.app,
            None,
            method,
            CORE,
            path,
            &[
                ("authorization", &bearer()),
                ("content-type", "application/json"),
            ],
            &body.to_string(),
        )
        .await
    }

    pub(super) fn pending(&self, username: &str, role: &str) -> (String, iroh::EndpointId) {
        self.pending_named(username, username, role)
    }

    pub(super) fn pending_named(
        &self,
        username: &str,
        display_name: &str,
        role: &str,
    ) -> (String, iroh::EndpointId) {
        self.gateway
            .members
            .invite(MemberRecord {
                invited_by: None,
                display_name: display_name.to_owned(),
                role_id: role.to_owned(),
                wants_private_bot: false,
                ..MemberRecord::for_test(username)
            })
            .unwrap();
        let code = self.gateway.members.issue_pairing_code(username).unwrap();
        let endpoint = SecretKey::generate().public();
        assert_eq!(
            self.gateway
                .members
                .request_join(
                    code.secret.expose(),
                    endpoint,
                    "Phone",
                    &self.gateway.tunnel.devices
                )
                .unwrap(),
            JoinCheck::Pending {
                role_id: role.to_owned(),
                invited_by: None
            }
        );
        let id = self
            .gateway
            .members
            .join_requests()
            .iter()
            .find(|request| request.username == username)
            .unwrap()
            .id
            .clone();
        (id, endpoint)
    }

    pub(super) async fn approve(&self, id: &str) -> Reply {
        self.call(
            Method::POST,
            &wonton_protocol::join_request_approve_path(id),
            Value::Null,
        )
        .await
    }

    pub(super) async fn join(&self, username: &str, role: &str) -> iroh::EndpointId {
        let (id, device) = self.pending(username, role);
        let reply = self.approve(&id).await;
        assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
        device
    }

    pub(super) async fn retry(&self) -> Reply {
        self.call(Method::POST, FAMILY_ROOM_SYNC_PATH, Value::Null)
            .await
    }

    pub(super) fn reopen(&self) -> Gateway {
        use crate::plugin::PluginManager;
        use crate::plugin::docker::Engine;
        use crate::plugin::image_worker::ImageWorker;
        use crate::plugin::lifecycle::LifecycleConfig;
        use crate::plugin::store::Store;

        let dir = &self.harness.data_dir;
        let config = LifecycleConfig {
            public: self.gateway.public.clone(),
            data_dir: dir.clone(),
            apps_dir: dir.join("apps"),
            shares_dir: dir.join("shares"),
            relay_dir: dir.join("relay"),
            core_container: None,
            tz: "UTC".into(),
            puid: 1000,
            pgid: 1000,
            install_timeout: std::time::Duration::from_secs(5),
            owner: "owner".into(),
            profile: self.gateway.owner.clone(),
            gateway_port: 8080,
            plugin_slice: None,
            instance: Default::default(),
        };
        let plugins = Arc::new(PluginManager::new(
            Engine::unreachable_for_test(),
            Store::open(dir.join("plugins")).unwrap(),
            self.harness.http.clone(),
            None,
            config,
            ImageWorker::in_process(),
        ));
        Gateway::new(
            self.gateway.public.clone(),
            self.gateway.owner.clone(),
            TOKEN.to_owned(),
            Arc::new(Members::open(dir.join("members.json")).unwrap()),
            plugins,
            None,
            self.harness.http.clone(),
            self.gateway.tunnel.clone(),
        )
        .with_matrix(Some(self.matrix.clone()))
        .with_roles(Arc::new(Roles::open(dir.join("roles.json")).unwrap()))
    }

    pub(super) fn room(&self) -> String {
        let state = self.fake.state();
        let rooms: Vec<_> = state
            .rooms
            .iter()
            .filter(|(id, _)| {
                let room = &state.room_state[*id];
                room.creator == self.matrix.admin_user_id()
                    && room
                        .events
                        .contains_key(&(FAMILY_ROOM_EVENT.to_owned(), String::new()))
            })
            .map(|(id, _)| id.clone())
            .collect();
        assert_eq!(rooms.len(), 1);
        rooms[0].clone()
    }

    pub(super) fn assert_people(&self, room: &str, people: &[(&str, u64)]) {
        let state = self.fake.state();
        let levels =
            &state.room_state[room].events[&("m.room.power_levels".to_owned(), String::new())];
        let room = &state.rooms[room];
        let expected = std::iter::once(("@owner:test".to_owned(), json!(100))).chain(
            people
                .iter()
                .map(|(user, level)| (format!("@{user}:test"), json!(level))),
        );
        let users: serde_json::Map<String, Value> = expected.collect();
        assert_eq!(levels["users"], json!(users));
        assert_eq!(levels["users_default"], 0);
        let mut joined: BTreeSet<_> = users.keys().cloned().collect();
        joined.insert(self.matrix.admin_user_id());
        assert_eq!(room.members, joined);
        assert!(room.invited.is_empty());
        for user in users.keys() {
            assert!(
                state.devices(user).is_empty(),
                "temporary session leaked: {user}"
            );
        }
    }
}
