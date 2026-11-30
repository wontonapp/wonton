//! 不可逆迁移：迁移开始后失败停在原地报不确定，之前失败照常回滚；迁移开始时的备份不能被下次升级删掉。

use super::super::backup;
use super::super::fake_host::{NEW, OLD};
use super::super::state::Outcome;
use super::common::*;

/// 迁移开始后出问题不回滚：把旧版本配到迁移过的数据上只会更糟。
#[tokio::test]
async fn an_irreversible_version_that_fails_stays_put_and_reports_uncertain() {
    let s = scene();
    s.begin(vec!["tuwunel".to_owned()]);
    s.host.world().unhealthy.insert(NEW.to_owned());
    s.run().await;

    let end = s.state();
    assert_eq!(end.result, Some(Outcome::Unresolved));
    assert_eq!(s.env_image(), NEW);
    assert_eq!(s.host.core_image(), NEW);
    assert!(s.host.did(&format!("run wonton-updater-volume-copy {OLD}")));
    assert!(
        s.host.did("stop wonton-tuwunel-1"),
        "用着卷的服务要先停：{:?}",
        s.host.log()
    );
    // 这份备份不能被下次升级删掉。
    let (deletable, _) = backup::deletable(&s.layout).unwrap();
    assert!(deletable.is_empty(), "{deletable:?}");
}

/// `starting` 之前失败还可以回滚：迁移还没开始。
#[tokio::test]
async fn an_irreversible_version_rolls_back_before_the_migration_starts() {
    let s = scene();
    s.begin(vec!["tuwunel".to_owned()]);
    s.host
        .world()
        .init_errors
        .insert(NEW.to_owned(), "拒绝".to_owned());
    s.run().await;
    assert_eq!(s.state().result, Some(Outcome::RolledBack));
    assert_eq!(s.env_image(), OLD);
}
