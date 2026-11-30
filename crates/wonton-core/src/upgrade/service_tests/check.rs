//! 查新版本：渠道上更新就给出，相同或更旧说已是最新，仓库连不上如实报告；后台文字跟着主人的语言。

use wonton_protocol::{CoreUpgradeCheck, CoreUpgradeFailure as Failure};

use super::super::fake_host::{NEW, label};
use super::super::{LABEL_MIGRATIONS, LABEL_VERSION};
use super::common::*;

#[tokio::test]
async fn a_new_digest_on_the_channel_is_offered_with_what_the_image_says() {
    let s = scene();
    label(&s.host, NEW, LABEL_MIGRATIONS, "tuwunel@0.5.0");
    s.upgrades.check_now(false).await;

    let status = s.upgrades.status(&langs()).await.unwrap();
    assert_eq!(status.channel.as_deref(), Some("stable"));
    assert_eq!(status.current.version.as_deref(), Some("0.1.0"));
    assert_eq!(status.current.digest.as_deref(), Some("sha256:old"));
    let CoreUpgradeCheck::Ready { offer } = status.check else {
        panic!("{:?}", status.check);
    };
    assert_eq!(offer.digest, "sha256:new");
    assert_eq!(offer.version.as_deref(), Some("0.2.0"));
    assert_eq!(offer.migrates, ["tuwunel"]);
}

#[tokio::test]
async fn the_running_digest_is_up_to_date() {
    let s = scene();
    s.host
        .world()
        .registry
        .insert(SOURCE.to_owned(), "sha256:old".to_owned());
    s.upgrades.check_now(false).await;
    assert_eq!(
        s.upgrades.status(&langs()).await.unwrap().check,
        CoreUpgradeCheck::UpToDate
    );
}

#[tokio::test]
async fn an_older_version_on_the_channel_is_not_an_upgrade() {
    let s = scene();
    label(&s.host, NEW, LABEL_VERSION, "0.0.9");
    s.upgrades.check_now(false).await;
    assert_eq!(
        s.upgrades.status(&langs()).await.unwrap().check,
        CoreUpgradeCheck::UpToDate
    );
    assert!(s.host.did(&format!("remove-image {NEW}")));
}

#[tokio::test]
async fn a_registry_that_cannot_be_reached_is_reported_as_such() {
    let s = scene();
    s.host.world().registry_error = Some("连不上".to_owned());
    s.upgrades.check_now(false).await;
    let CoreUpgradeCheck::Failed { problem } = s.upgrades.status(&langs()).await.unwrap().check
    else {
        panic!();
    };
    assert_eq!(problem.reason, Failure::RegistryUnavailable);
}

/// 后台文字按主人的语言写（ADR-0043）：主人最近用 ja 就是日文，没见过的语言回退英文。
/// 期望值由目录本身格式化出来，再断言两种请求真的给出两种语言。
#[tokio::test]
async fn background_problems_follow_the_owner_language() {
    let mut messages = Vec::new();
    for (header, tag) in [("ja", "ja"), ("fr-FR", "en")] {
        let s = scene();
        let core = s.layout.data_dir.join("core");
        std::fs::create_dir_all(&core).unwrap();
        std::fs::write(core.join("owner.json"), r#"{"username": "owner"}"#).unwrap();
        let dir = crate::plugin::store::people_languages_dir(&s.layout.data_dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::plugin::store::write_json(
            &dir.join("people-languages.json"),
            &std::collections::BTreeMap::from([("owner".to_owned(), header.to_owned())]),
        )
        .unwrap();
        s.host.world().registry_error = Some("连不上".to_owned());
        s.upgrades.check_now(false).await;
        let CoreUpgradeCheck::Failed { problem } = s.upgrades.status(&langs()).await.unwrap().check
        else {
            panic!();
        };
        let expected = crate::l10n::CATALOG.negotiate(&[tag]);
        assert_eq!(
            problem.message,
            crate::l10n::CATALOG.format(
                expected,
                "upgrade-latest-version-failed",
                &[("source", SOURCE.into()), ("error", "连不上".into())],
            ),
            "{header}"
        );
        messages.push(problem.message);
    }
    assert_ne!(messages[0], messages[1], "ja 和 en 要不同");
}
