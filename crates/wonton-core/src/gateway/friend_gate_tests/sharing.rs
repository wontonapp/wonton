//! 分享按对方角色的 `open_apps` 判定（ADR-0088 第 4 节）：角色没开的应用 400，开了就能分享；
//! 角色改了，已经分享的应用立刻按新范围，不用重建连接。

use hyper::{Method, StatusCode};
use serde_json::{Value, json};
use wonton_protocol::role_path;

use super::common::*;

impl Rig {
    /// 改“朋友”角色的“能打开哪些应用”。
    async fn set_open_apps(&self, plugin_ids: &[&str]) {
        let (status, body) = self
            .owner(
                Method::PUT,
                &role_path("friend"),
                json!({
                    "name": "朋友",
                    "permissions": {
                        "open_apps": {"type": "selected", "plugin_ids": plugin_ids},
                    },
                }),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    async fn share_with_game(&self, user_id: &str) -> (StatusCode, Value) {
        self.owner(
            Method::POST,
            "/_wonton/api/shares",
            json!({
                "plugin_id": "app.game",
                "recipient": {"type": "friend", "user_id": user_id},
                "expires_at_ms": null,
                "acknowledge_risk": true,
            }),
        )
        .await
    }

    /// 测试用：往插件表登记一个带网页的插件（不经 Docker，入口一律当成能用）。
    async fn register_plugin(&self, manifest: crate::plugin::manifest::Manifest) {
        self.manager
            .register_for_test(manifest, crate::plugin::PluginStatus::Running, None);
    }

    async fn friend_row(&self) -> Value {
        let (status, friends) = self
            .owner(Method::GET, "/_wonton/api/friends", Value::Null)
            .await;
        assert_eq!(status, StatusCode::OK, "{friends}");
        friends["friends"][0].clone()
    }
}

#[tokio::test]
async fn sharing_follows_the_friend_role_scope_immediately() {
    let rig = start().await;
    // 网关先看插件装没装：登记一个带网页的 app.game，角色判定在它后面。
    let manifest = crate::plugin::PluginPackage::manifest_of(
        &super::tests::WHOAMI.replace("app.whoami", "app.game"),
        &crate::plugin::languages::Languages::default(),
    )
    .unwrap();
    rig.register_plugin(manifest).await;
    let alice = rig
        .friends
        .accept("@alice:one.example.test", Some("Alice"), 1, |_| false)
        .unwrap();
    assert_eq!(alice.role_id, "friend");

    // “朋友”模板初始不开放任何应用：分享直接 400。
    let (status, body) = rig.share_with_game(&alice.user_id).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["kind"], "invalid_input");

    // 角色把应用开进来：能分享，好友名单里看得到。
    rig.set_open_apps(&["app.game"]).await;
    let (status, body) = rig.share_with_game(&alice.user_id).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let row = rig.friend_row().await;
    assert_eq!(row["shared_plugins"], json!(["app.game"]), "{row}");
    assert_eq!(row["role_id"], "friend");

    // 角色把应用挪出去：已经分享的立刻不生效。
    rig.set_open_apps(&[]).await;
    let row = rig.friend_row().await;
    assert_eq!(row["shared_plugins"], json!([]), "{row}");
}
