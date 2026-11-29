use super::client::{Account, invite, join, register_user};
use super::cluster::Cluster;
use crate::http::HttpClient;

/// 在编号为 `index` 的测试服务器上注册一个用户。
pub(crate) async fn register_user_on(
    cluster: &Cluster,
    index: usize,
    user: &str,
    registration_secret: &str,
) -> Account {
    let server = &cluster.servers[index];
    register_user(
        &HttpClient::new(),
        &server.address,
        registration_secret,
        user,
        false,
    )
    .await
}

/// 热加载生效有先后：重试到邀请被本机名单拒（同步 403）为止。
pub(crate) async fn expect_invite_rejected(
    cluster: &Cluster,
    inviter: &Account,
    room: &str,
    user: &str,
) {
    let server = &cluster.servers[0];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while std::time::Instant::now() < deadline {
        match invite(server, inviter, room, user).await {
            Ok(()) => tokio::time::sleep(std::time::Duration::from_millis(500)).await,
            Err(error) => {
                assert!(error.contains("not allowed"), "{error}");
                return;
            }
        }
    }
    panic!("热加载后名单内的邀请没有被拒");
}

/// 重试到邀请放行且对端加入成功为止。
pub(crate) async fn expect_invite_accepted(
    cluster: &Cluster,
    inviter: &Account,
    room: &str,
    guest: &Account,
) {
    let server = &cluster.servers[0];
    let peer = &cluster.servers[1];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while std::time::Instant::now() < deadline {
        if invite(server, inviter, room, &guest.user_id).await.is_ok()
            && join(peer, &guest.token, room).await.is_ok()
        {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    panic!("恢复名单后对端没有加入");
}
