use std::collections::BTreeSet;

use super::super::allowlist_toml;
use super::{
    Cluster, cluster_config, create_room, expect_invite_rejected, invite, register_user_on,
};
use crate::http::HttpClient;
use crate::matrix::Matrix;

/// 核心自己经管理房间命令重读（ADR-0116）：同一个接口 `FederationConfig` 用的是它。
#[test]
#[ignore = "需要 Docker，跑一遍约一分钟"]
fn the_real_server_reloads_the_admin_room_command() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let self_name = format!("{}.wonton.internal", &crate::secret::random_token()[..24]);
        let peer_name = format!("{}.wonton.internal", &crate::secret::random_token()[..24]);
        let registration_secret = crate::secret::random_token();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("self.toml"),
            cluster_config(&self_name, &[], &registration_secret),
        )
        .unwrap();
        std::fs::write(
            dir.path().join("fed.toml"),
            allowlist_toml(&BTreeSet::from([peer_name.clone()])),
        )
        .unwrap();
        std::fs::write(
            dir.path().join("peer.toml"),
            cluster_config(&peer_name, &[&self_name], &registration_secret),
        )
        .unwrap();
        let cluster = Cluster::start(
            &dir,
            &[("self.toml", Some("fed.toml")), ("peer.toml", None)],
        )
        .await;
        let self_server = &cluster.servers[0];
        let fed_path = self_server.fed_path.as_ref().expect("本机才有 fed.toml");

        let state = tempfile::tempdir().unwrap();
        let matrix = Matrix::connect(
            &cluster.matrix_config(0, &registration_secret),
            state.path(),
            HttpClient::new(),
        )
        .await
        .unwrap();
        let self_user = register_user_on(&cluster, 0, "u0", &registration_secret).await;
        let peer_user = register_user_on(&cluster, 1, "v0", &registration_secret).await;

        // 名单里有对端：跨机邀请成立。
        let room = create_room(self_server, &self_user).await;
        invite(self_server, &self_user, &room, &peer_user.user_id)
            .await
            .unwrap();

        // 换成空名单，靠管理房间命令重读：名单内的也被拒。
        std::fs::write(fed_path, allowlist_toml(&BTreeSet::new())).unwrap();
        matrix.reload_config().await.unwrap();
        let fresh = register_user_on(&cluster, 1, "v1", &registration_secret).await;
        let room = create_room(self_server, &self_user).await;
        expect_invite_rejected(&cluster, &self_user, &room, &fresh.user_id).await;
    });
}
