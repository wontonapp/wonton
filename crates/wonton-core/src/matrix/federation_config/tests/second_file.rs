use std::collections::BTreeSet;

use super::super::allowlist_toml;
use super::{
    Cluster, cluster_config, create_room, expect_invite_accepted, expect_invite_rejected, invite,
    join, register_user_on,
};

/// 真实 Tuwunel（v1.9.4）：两份配置里的名单生效，原地重写第二份后经管理房间命令热加载，
/// 名单外的邀请被拒、名单内的放行（ADR-0050）。这里的服务器经 Docker 网络别名互相直连，
/// 经核心转发组件的出站在 `proxy_tests.rs`。
#[test]
#[ignore = "需要 Docker，跑一遍约一分钟"]
fn the_real_server_hot_reloads_the_allowlist_from_the_second_file() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        // 服务器名的标签不能超过 DNS 的 63 字符上限（Tuwunel 启动就校验），取 24 个小写十六进制字符。
        let self_name = format!("{}.wonton.internal", &crate::secret::random_token()[..24]);
        let peer_name = format!("{}.wonton.internal", &crate::secret::random_token()[..24]);
        let stray_name = format!("{}.wonton.internal", &crate::secret::random_token()[..24]);
        let registration_secret = crate::secret::random_token();

        let dir = tempfile::tempdir().unwrap();
        // 本机名单来自第二份配置文件（secrets/tuwunel/wonton-fed.toml 的角色），另两台把本机放进各自名单。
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
        std::fs::write(
            dir.path().join("stray.toml"),
            cluster_config(&stray_name, &[&self_name], &registration_secret),
        )
        .unwrap();

        let cluster = Cluster::start(
            &dir,
            &[
                ("self.toml", Some("fed.toml")),
                ("peer.toml", None),
                ("stray.toml", None),
            ],
        )
        .await;
        let self_server = &cluster.servers[0];
        let fed_path = self_server.fed_path.as_ref().expect("本机才有 fed.toml");

        let self_user = register_user_on(&cluster, 0, "u0", &registration_secret).await;
        let peer_user = register_user_on(&cluster, 1, "v0", &registration_secret).await;

        // 初值名单里有对端：跨机邀请成立，对端能加入。
        let room = create_room(self_server, &self_user).await;
        invite(self_server, &self_user, &room, &peer_user.user_id)
            .await
            .unwrap();
        join(&cluster.servers[1], &peer_user.token, &room)
            .await
            .unwrap();

        // 名单外：本机名单直接拒（同步 403）。
        let stray_user = register_user_on(&cluster, 2, "w0", &registration_secret).await;
        let room = create_room(self_server, &self_user).await;
        let error = invite(self_server, &self_user, &room, &stray_user.user_id)
            .await
            .unwrap_err();
        assert!(error.contains("not allowed"), "{error}");

        // 重写第二份成空名单 + 管理房间命令：名单内的也被拒。
        std::fs::write(fed_path, allowlist_toml(&BTreeSet::new())).unwrap();
        cluster.reload(0, &registration_secret).await;
        let fresh = register_user_on(&cluster, 1, "v1", &registration_secret).await;
        let room = create_room(self_server, &self_user).await;
        expect_invite_rejected(&cluster, &self_user, &room, &fresh.user_id).await;

        // 改回名单 + 管理房间命令：放行恢复，对端能加入。
        std::fs::write(
            fed_path,
            allowlist_toml(&BTreeSet::from([peer_name.clone()])),
        )
        .unwrap();
        cluster.reload(0, &registration_secret).await;
        let fresh = register_user_on(&cluster, 1, "v2", &registration_secret).await;
        let room = create_room(self_server, &self_user).await;
        expect_invite_accepted(&cluster, &self_user, &room, &fresh).await;
    });
}
