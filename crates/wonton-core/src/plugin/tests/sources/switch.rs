//! 换来源：上传的插件可以改跟一个仓库，内容没变的包只能从别的来源换过去。

use wonton_protocol::PluginTrust;

use super::super::super::UpgradeTo;
use super::super::github::zh;

use super::common::*;

#[tokio::test]
async fn switching_an_upload_to_a_repository_starts_following_that_repository() {
    let (github, _docker, m, _dir) = manager().await;
    let first = m
        .preview_upload(package(&hello("1.0.0", "")), &zh())
        .await
        .unwrap();
    m.install_source(&install_request(&first)).await.unwrap();

    let v2 = hello("2.0.0", "");
    github.publish(REPO, "v2.0.0", &[("docker-compose.yml", &v2)]);
    let preview = m
        .preview_upgrade(
            &id(),
            UpgradeTo::Source("https://github.com/acme/hello".to_owned()),
            None,
            &zh(),
        )
        .await
        .unwrap();
    assert_eq!(preview.source.as_deref(), Some("github:acme/hello@v2.0.0"));
    let switched = preview
        .notices
        .iter()
        .find(|n| n.text.contains("来源从"))
        .expect("来源变了要提示");
    assert!(switched.emphasis);
    assert!(switched.text.contains("你上传的文件"), "{}", switched.text);
    m.upgrade_source(&id(), &upgrade_request(&preview), &super::langs())
        .await
        .unwrap();
    let installed = m.installed_plugin(&id(), &zh()).unwrap();
    assert_eq!(installed.trust, PluginTrust::Community);
    assert_eq!(installed.provider.as_deref(), Some("github.com/acme/hello"));

    let v3 = hello("3.0.0", "");
    github.publish(REPO, "v3.0.0", &[("docker-compose.yml", &v3)]);
    m.check_upgrades_now().await;
    let offer = m.installed_plugin(&id(), &zh()).unwrap().upgrade.unwrap();
    assert_eq!(offer.version, "3.0.0");
}

#[tokio::test]
async fn the_same_content_can_only_be_switched_to_from_another_source() {
    let (github, _docker, m, _dir) = manager().await;
    let compose = hello("1.0.0", "");
    let first = m.preview_upload(package(&compose), &zh()).await.unwrap();
    m.install_source(&install_request(&first)).await.unwrap();

    let err = m
        .preview_upgrade(
            &id(),
            UpgradeTo::Upload(Box::new(package(&compose))),
            None,
            &zh(),
        )
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "invalid_input", "{err}");

    github.publish(REPO, "v1.0.0", &[("docker-compose.yml", &compose)]);
    let preview = m
        .preview_upgrade(
            &id(),
            UpgradeTo::Source("acme/hello".to_owned()),
            None,
            &zh(),
        )
        .await
        .unwrap();
    assert!(texts(&preview).iter().any(|t| t.contains("来源从")));
    m.upgrade_source(&id(), &upgrade_request(&preview), &super::langs())
        .await
        .unwrap();
    let installed = m.installed_plugin(&id(), &zh()).unwrap();
    assert_eq!(installed.provider.as_deref(), Some("github.com/acme/hello"));
}
