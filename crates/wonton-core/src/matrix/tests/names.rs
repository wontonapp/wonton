use std::collections::BTreeSet;

use super::super::BotSpec;
use super::super::fake::{User, start};
use super::common::{connect, members, spec};

#[tokio::test]
async fn bot_names_skip_reserved_taken_and_deactivated_accounts() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    let none = BTreeSet::new();
    // 和主人、核心的管理账号重名的不用。
    let owner = matrix.provision_bot(&spec("owner", &none)).await.unwrap();
    assert_eq!(owner.account.user_id, "@owner-2:test");
    let core = matrix
        .provision_bot(&spec("wonton-core", &none))
        .await
        .unwrap();
    assert_eq!(core.account.user_id, "@wonton-core-2:test");
    // 别的插件的 Bot 用掉的跳过。
    let taken = BTreeSet::from(["echo".to_owned()]);
    let second = matrix.provision_bot(&spec("echo", &taken)).await.unwrap();
    assert_eq!(second.account.user_id, "@echo-2:test");
    // 停用的账号（删除数据卸载过）不能再登录，也退出了房间：换下一个名字。
    matrix.deactivate("@echo-2:test").await.unwrap();
    assert!(fake.state().user("@echo-2:test").deactivated);
    assert!(!members(&fake, &second.account.home_room).contains("@echo-2:test"));
    let third = matrix.provision_bot(&spec("echo", &taken)).await.unwrap();
    assert_eq!(third.account.user_id, "@echo-3:test");

    // 记录里的账号已经停用：如实报错，不悄悄换一个账号。
    let previous = second.account.clone();
    let err = matrix
        .provision_bot(&BotSpec {
            previous: Some(&previous),
            ..spec("echo", &taken)
        })
        .await
        .unwrap_err();
    assert_eq!(err.errcode(), "M_USER_DEACTIVATED", "{err}");
}

#[tokio::test]
async fn an_existing_account_is_never_taken_over_by_a_new_bot() {
    let (fake, config) = start().await;
    let dir = tempfile::tempdir().unwrap();
    let matrix = connect(&dir, &config).await;
    // 家人的账号恰好叫 echo，现在没有登录着的设备：JWT 登录会直接登录进去，所以要跳过。
    fake.state()
        .users
        .insert("@echo:test".into(), User::default());
    let none = BTreeSet::new();
    let bot = matrix.provision_bot(&spec("echo", &none)).await.unwrap();
    assert_eq!(bot.account.user_id, "@echo-2:test");
    assert!(
        fake.state().devices("@echo:test").is_empty(),
        "没有登录进已有的账号"
    );
    // 这个插件记录在案的 Bot 才能登录已有的账号。
    let previous = bot.account.clone();
    let again = matrix
        .provision_bot(&BotSpec {
            previous: Some(&previous),
            ..spec("echo", &none)
        })
        .await
        .unwrap();
    assert_eq!(again.account.user_id, "@echo-2:test");
}
