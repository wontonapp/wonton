use std::os::unix::fs::PermissionsExt;

use super::super::Matrix;
use super::super::fake::{User, start};
use super::common::connect;
use crate::http::HttpClient;

#[tokio::test]
async fn the_admin_account_is_registered_once_and_its_token_kept_private() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let first = connect(&dir, &config).await;
    let saved = dir.path().join("matrix-admin-token");
    let mode = std::fs::metadata(&saved).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert_eq!(first.admin_user_id(), "@wonton-core:test");
    // 管理账号被服务器邀请进管理房间；核心连上就加入，热加载用这个账号发命令。
    assert!(
        fake.state().rooms[super::fake::ADMIN_ROOM_ID]
            .members
            .contains("@wonton-core:test")
    );

    // 核心重启：令牌还有效就沿用，不再注册；管理房间已经进去了，也不再有写请求。
    let again = connect(&dir, &config).await;
    assert_eq!(again.admin_token, first.admin_token);
    assert_eq!(fake.state().registrations, 1);

    // 令牌失效（比如 Tuwunel 吊销了它）：账号已经在了，用核心签的 JWT 登录拿新令牌。
    fake.state().tokens.clear();
    let relogged = connect(&dir, &config).await;
    assert_ne!(relogged.admin_token, first.admin_token);
    assert_eq!(fake.state().registrations, 1);
    let kept = std::fs::read_to_string(&saved).unwrap();
    assert_eq!(kept, relogged.admin_token);
}

#[tokio::test]
async fn a_wrong_shared_secret_is_refused_by_tuwunel() {
    let (_fake, mut config) = start().await;
    config.registration_secret = "wrong".into();
    let dir = tempfile::tempdir().unwrap();
    let Err(error) = Matrix::connect(&config, dir.path(), HttpClient::new()).await else {
        panic!("共享密钥不对时不能拿到管理令牌");
    };
    assert_eq!(error.errcode(), "M_FORBIDDEN", "{error}");
    assert!(!dir.path().join("matrix-admin-token").exists());
}

#[tokio::test]
async fn an_account_that_is_not_a_server_admin_stops_the_core() {
    // 管理账号的用户名先被 JWT 登录建成了普通账号：注册报 M_USER_IN_USE，登录能拿到令牌，但没被邀请进管理房间。
    let (fake, config) = start().await;
    fake.state()
        .users
        .insert("@wonton-core:test".into(), User::default());
    let dir = tempfile::tempdir().unwrap();
    let Err(error) = Matrix::connect(&config, dir.path(), HttpClient::new()).await else {
        panic!("管理账号不是服务器管理员时核心不能启动");
    };
    assert_eq!(error.errcode(), "M_FORBIDDEN", "{error}");
}
