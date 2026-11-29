//! 列表与可更新：侧边栏和商店的升级提示，哪些插件和来源算可更新。

use super::*;

#[tokio::test]
async fn updates_flag_added_app_rows_and_the_store_row() {
    let rig = Rig::new().await;
    let mut plugins = Vec::new();
    for index in 0..10 {
        let mut plugin = web_page(&format!("app.plugin-{index}"));
        if index == 0 {
            plugin.upgrade = Some(UpgradeOffer {
                version: "2.0.0".to_owned(),
                release_notes: None,
                permissions_changed: false,
            });
        }
        plugins.push(plugin);
    }
    rig.core.set_lists(vec![plugins]);
    connected_with_store(&rig).await;

    // 首份插件列表默认进入我的应用，行和商店都显示升级提示。
    let view = rig
        .wait_for(|view| view.updatable.len() == 1 && view.sidebar.apps.len() == 10)
        .await;
    assert_eq!(view.sidebar.updates, 1);
    assert!(!view.sidebar.settings_badge);

    assert_eq!(
        view.sidebar.apps[0].plugin_id.as_deref(),
        Some("app.plugin-0")
    );
    assert!(view.sidebar.apps[0].badge.update);
    assert_eq!(view.sidebar.updates, 1);
}

#[tokio::test]
async fn store_versions_count_as_updates_when_the_check_has_not_run() {
    let rig = Rig::new().await;
    // 从商店装的应用有来源；升级检查还没跑到时，商店里版本号和装着的不一样，也算可更新
    // （和行尾“更新”按钮同一个口径）。
    let mut photos = running(PHOTOS);
    photos.source = Some("github:owner/app.photos@v1.0.0".to_owned());
    rig.core.set_lists(vec![vec![photos]]);
    let mut store = listing();
    let mut photos = store.official.plugins.remove(0);
    photos.version = "2.0.0".to_owned();
    photos.installed_version = Some("1.0.0".to_owned());
    assert_eq!(photos.id, PHOTOS);
    store.official.plugins = vec![photos];
    rig.core.answer(
        Method::GET,
        "/_wonton/api/store",
        Canned(200, serde_json::to_string(&store).unwrap()),
    );
    connected_with_store(&rig).await;

    // 升级检查还没跑到：商店里版本号和装着的不一样，也算可更新（和行尾“更新”按钮同一个口径）。
    let view = rig
        .wait_for(|view| view.updatable.len() == 1 && view.sidebar.updates == 1)
        .await;
    assert_eq!(view.updatable[0].version, "2.0.0");
    assert_eq!(
        view.sidebar.apps.len(),
        0,
        "没有网页的插件点不开，不进侧边栏"
    );
}

/// 本地装的插件（主人上传的包，没有来源）核心升不了：升级接口对没有 origin 的记录直接报
/// not_found。商店里版本号不一样也不算可更新，不然“全部更新”答应了核心做不到的事。
#[tokio::test]
async fn a_locally_installed_plugin_is_not_counted_as_updatable() {
    let rig = Rig::new().await;
    rig.core.set_lists(vec![vec![running(PHOTOS)]]);
    let mut store = listing();
    let mut photos = store.official.plugins.remove(0);
    photos.version = "2.0.0".to_owned();
    photos.installed_version = Some("1.0.0".to_owned());
    store.official.plugins = vec![photos];
    rig.core.answer(
        Method::GET,
        "/_wonton/api/store",
        Canned(200, serde_json::to_string(&store).unwrap()),
    );
    connected_with_store(&rig).await;

    let view = rig.app.plugins();
    assert_eq!(
        view.updatable,
        [],
        "本地装的插件不算可更新：{:?}",
        view.updatable
    );
    assert_eq!(view.sidebar.updates, 0);
}

/// 预装插件（核心随包带的默认插件）没有来源，但升级走官方索引、核心查到了报价：照样算可更新。
/// 行尾的“更新”按报价显示，不只靠“全部更新”顺带升它。
#[tokio::test]
async fn a_preinstalled_plugin_with_an_offer_stays_updatable() {
    let rig = Rig::new().await;
    rig.core.set_lists(vec![vec![upgradable(PHOTOS)]]);
    let mut store = listing();
    let mut photos = store.official.plugins.remove(0);
    photos.version = "2.0.0".to_owned();
    photos.installed_version = Some("1.0.0".to_owned());
    store.official.plugins = vec![photos];
    rig.core.answer(
        Method::GET,
        "/_wonton/api/store",
        Canned(200, serde_json::to_string(&store).unwrap()),
    );
    connected_with_store(&rig).await;

    let view = rig.wait_for(|view| view.updatable.len() == 1).await;
    assert_eq!(view.updatable[0].plugin_id, PHOTOS);
    assert_eq!(view.updatable[0].version, "2.0.0");
    assert_eq!(view.sidebar.updates, 1);
}
