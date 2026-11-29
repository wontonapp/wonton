//! 上传的包：按暂存的来源安装，确认页写明来源和留着的旧数据，主人可以主动换版本。

use wonton_protocol::PluginTrust;

use super::super::super::UpgradeTo;
use super::super::github::zh;

use super::common::*;

#[tokio::test]
async fn an_uploaded_package_is_confirmed_and_installed_like_any_other_source() {
    let (_github, _docker, m, _dir) = manager().await;
    // 上传的系统插件和普通插件一样能卸、能换版本，信任是本地来源。
    let compose = hello("1.0.0", "  author: {name: 张三}\n").replace("kind: app", "kind: system");
    let preview = m.preview_upload(package(&compose), &zh()).await.unwrap();

    let source = preview.source.clone().unwrap();
    assert_eq!(source, format!("upload:{}", preview.digest));
    assert_eq!(preview.trust, PluginTrust::Local);
    assert_eq!(preview.provider, None);
    let notices = texts(&preview);
    assert!(
        notices[0].contains("你上传的文件") && notices[0].contains("张三"),
        "{notices:?}"
    );
    assert!(preview.notices[0].emphasis);
    assert!(notices[1].contains("ghcr.io/acme/web"), "{notices:?}");
    assert!(!notices[1].contains("1.0.0"), "只写仓库：{notices:?}");

    m.install_source(&install_request(&preview)).await.unwrap();
    let installed = m.installed_plugin(&id(), &zh()).unwrap();
    assert_eq!(installed.trust, PluginTrust::Local);
    assert_eq!(installed.provider, None);
    assert!(installed.removable);

    // 预装任务还没把 ID 放进集合时，记录上的 bundled 标记也要让视图按系统插件显示。
    let mut record = m.store.load(&id()).unwrap().unwrap();
    record.bundled = true;
    m.store.save(&record).unwrap();
    let installed = m.installed_plugin(&id(), &zh()).unwrap();
    assert!(!installed.removable);
    assert_eq!(installed.trust, PluginTrust::System);

    let gone = m.fetch_source(&source).await.unwrap_err();
    assert_eq!(gone.kind(), "not_found", "装上之后不再暂存：{gone}");
}

#[tokio::test]
async fn a_staged_upload_cannot_be_swapped_after_the_preview() {
    let (_github, _docker, m, _dir) = manager().await;
    let preview = m
        .preview_upload(package(&hello("1.0.0", "")), &zh())
        .await
        .unwrap();
    let mut request = install_request(&preview);
    request.digest = format!("sha256:{}", "0".repeat(64));
    let err = m.install_source(&request).await.unwrap_err();
    assert_eq!(err.kind(), "changed", "{err}");
}

#[tokio::test]
async fn an_unreviewed_preview_names_the_repository_that_provides_it() {
    let (github, _docker, m, _dir) = manager().await;
    let compose = hello("1.0.0", "");
    github.publish(REPO, "v1.0.0", &[("docker-compose.yml", &compose)]);
    let preview = m.preview_source("github:acme/hello", &zh()).await.unwrap();
    assert_eq!(preview.trust, PluginTrust::Community);
    assert_eq!(preview.provider.as_deref(), Some("github.com/acme/hello"));
    assert!(
        texts(&preview)[0].contains("github.com/acme/hello"),
        "{:?}",
        texts(&preview)
    );
}

#[tokio::test]
async fn leftover_data_under_the_same_id_is_called_out_before_installing() {
    let (_github, _docker, m, _dir) = manager().await;
    let first = m
        .preview_upload(package(&hello("1.0.0", "")), &zh())
        .await
        .unwrap();
    assert!(!texts(&first).iter().any(|t| t.contains("留着")));
    m.install_source(&install_request(&first)).await.unwrap();
    m.uninstall_detached(id(), false, Vec::new(), true, super::langs())
        .await
        .unwrap();

    let again = m
        .preview_upload(package(&hello("1.0.0", "  author: {name: 别人}\n")), &zh())
        .await
        .unwrap();
    let notice = again
        .notices
        .iter()
        .find(|n| n.text.contains("留着"))
        .expect("要提示留着的数据");
    assert!(notice.emphasis);
    assert!(again.blocked.is_none(), "只提示，不拦");
}

#[tokio::test]
async fn the_owner_can_go_back_to_an_older_version_after_a_warning() {
    let (_github, _docker, m, _dir) = manager().await;
    let v2 = m
        .preview_upload(package(&hello("2.0.0", "")), &zh())
        .await
        .unwrap();
    m.install_source(&install_request(&v2)).await.unwrap();

    let older = package(&hello("1.0.0", ""));
    let preview = m
        .preview_upgrade(&id(), UpgradeTo::Upload(Box::new(older)), None, &zh())
        .await
        .unwrap();
    assert_eq!(preview.upgrade_from.as_deref(), Some("2.0.0"));
    assert!(preview.notices[0].emphasis);
    assert!(
        preview.notices[0].text.contains("旧"),
        "{:?}",
        texts(&preview)
    );

    m.upgrade_source(&id(), &upgrade_request(&preview), &super::langs())
        .await
        .unwrap();
    assert_eq!(m.installed_plugin(&id(), &zh()).unwrap().version, "1.0.0");
}

#[tokio::test]
async fn the_same_package_is_refused_and_a_changed_one_with_the_same_version_is_not() {
    let (_github, _docker, m, _dir) = manager().await;
    let compose = hello("1.0.0", "");
    let first = m.preview_upload(package(&compose), &zh()).await.unwrap();
    m.install_source(&install_request(&first)).await.unwrap();

    let same = m
        .preview_upgrade(
            &id(),
            UpgradeTo::Upload(Box::new(package(&compose))),
            None,
            &zh(),
        )
        .await
        .unwrap_err();
    assert_eq!(same.kind(), "invalid_input", "{same}");

    let rebuilt = package(&hello("1.0.0", "  author: {name: 开发中}\n"));
    m.preview_upgrade(&id(), UpgradeTo::Upload(Box::new(rebuilt)), None, &zh())
        .await
        .unwrap();

    let other = hello("1.1.0", "").replace("id: app.hello", "id: app.other");
    let err = m
        .preview_upgrade(
            &id(),
            UpgradeTo::Upload(Box::new(package(&other))),
            None,
            &zh(),
        )
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "invalid_input", "{err}");
}
