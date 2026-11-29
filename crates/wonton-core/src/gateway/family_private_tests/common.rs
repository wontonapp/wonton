//! 夹具：装好私人 Bot 插件的临时栈（[`Bed`]，起栈见 [`super::stack`]），和对网关的批准/重试调用。

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;

use hyper::Method;
use iroh::SecretKey;
use serde_json::Value;
use wonton_protocol::{BotRef, MEMBER_SYNC_PATH};

use crate::gateway::family_tests::{bearer, send_as};
use crate::gateway::tests::{CORE, Reply};
use crate::gateway::{Gateway, router};
use crate::matrix::{Matrix, fake};
use crate::members::{MemberRecord, Members};
use crate::plugin::docker::Engine;
use crate::plugin::fake_docker::FakeDocker;

pub(super) const AGENT: &str = "app.echo";
pub(super) const PACKAGE: &str = r#"
services:
  bot:
    image: echo
    environment:
      TOKEN: ${WONTON_MATRIX_ACCESS_TOKEN}
      ROOM: ${WONTON_MATRIX_HOME_ROOM}
    volumes: ["${WONTON_BOT_DATA}:/data"]
x-wonton:
  spec: '0.5'
  id: app.echo
  version: 1.0.0
  kind: agent
  title: {zh: 回声, en: Echo}
  description: {zh: 回声, en: Echo}
  agent: {protocol: matrix}
  bots: {services: [bot]}
  permissions: [matrix.bot, storage.home:write]
"#;

pub(super) struct Bed {
    pub(super) dir: tempfile::TempDir,
    pub(super) docker: FakeDocker,
    pub(super) engine: Engine,
    pub(super) fake: fake::Fake,
    pub(super) matrix: Arc<Matrix>,
    pub(super) gateway: Arc<Gateway>,
}

impl Bed {
    pub(super) async fn call(&self, method: Method, path: &str, body: Value) -> Reply {
        call(&self.gateway, method, path, body).await
    }

    pub(super) fn pending(&self, username: &str, private_bot: bool) -> (String, iroh::EndpointId) {
        pending(&self.gateway, username, private_bot)
    }

    pub(super) async fn approve(&self, id: &str) -> Reply {
        approve(&self.gateway, id).await
    }

    pub(super) async fn retry(&self) -> Reply {
        self.call(Method::POST, MEMBER_SYNC_PATH, Value::Null).await
    }

    pub(super) fn bot(&self, username: &str) -> BotRef {
        self.gateway
            .members
            .get(username)
            .unwrap()
            .private_bot
            .unwrap()
    }

    pub(super) fn home(&self, username: &str) -> std::path::PathBuf {
        crate::private_home::path(self.dir.path(), username).unwrap()
    }

    pub(super) async fn reopen(&mut self) {
        self.reopen_with(self.gateway.media.clone()).await;
    }

    /// 同 [`Self::reopen`]，换上 `media`。
    pub(super) async fn reopen_with(&mut self, media: Option<Arc<crate::media::Media>>) {
        let members = Arc::new(Members::open(self.dir.path().join("members.json")).unwrap());
        let ids = fs::metadata(self.dir.path()).unwrap();
        self.gateway = Self::gateway(
            self.dir.path(),
            self.engine.clone(),
            self.matrix.clone(),
            self.gateway.tunnel.clone(),
            members,
            crate::plugin::hostdir::Owner {
                uid: ids.uid(),
                gid: ids.gid(),
            },
            true,
            None,
            media,
        );
        self.gateway.plugins.restore().await.unwrap();
    }
}

pub(super) async fn call(gateway: &Arc<Gateway>, method: Method, path: &str, body: Value) -> Reply {
    send_as(
        &router(gateway.clone()),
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

pub(super) fn pending(
    gateway: &Gateway,
    username: &str,
    private_bot: bool,
) -> (String, iroh::EndpointId) {
    gateway
        .members
        .invite(MemberRecord {
            role_id: "family".into(),
            wants_private_bot: private_bot,
            ..MemberRecord::for_test(username)
        })
        .unwrap();
    let code = gateway.members.issue_pairing_code(username).unwrap();
    let device = SecretKey::generate().public();
    gateway
        .members
        .request_join(
            code.secret.expose(),
            device,
            "Phone",
            &gateway.tunnel.devices,
        )
        .unwrap();
    let id = gateway
        .members
        .join_requests()
        .iter()
        .find(|request| request.username == username)
        .unwrap()
        .id
        .clone();
    (id, device)
}

pub(super) async fn approve(gateway: &Arc<Gateway>, id: &str) -> Reply {
    call(
        gateway,
        Method::POST,
        &wonton_protocol::join_request_approve_path(id),
        Value::Null,
    )
    .await
}
