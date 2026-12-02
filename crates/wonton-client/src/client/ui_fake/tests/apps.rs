//! 设置里“我的应用”的行点开详情带上分享状态。

use super::super::super::ClientCore;
use crate::client::ui_fake_plugin_detail;

/// 设置里的“我的应用”要能点开详情看分享：行里有两个插件，主人在假数据里是主人，
/// 一个应用已经分享给一位好友、另一个一个都没有。
#[test]
fn my_apps_rows_open_details_with_share_state() {
    let dir = std::env::temp_dir().join(format!("wonton-ui-fake-apps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let core = ClientCore::new_ui_fake(dir.to_string_lossy().into_owned()).unwrap();
    let rows = core.plugins().sidebar.apps;
    assert_eq!(
        rows.iter()
            .filter_map(|app| app.plugin_id.as_deref())
            .collect::<Vec<_>>(),
        [
            ui_fake_plugin_detail::BUDGET_ID,
            ui_fake_plugin_detail::HUB_ID,
        ]
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    assert!(runtime.block_on(core.me()).unwrap().is_owner);
    let detail = |id: &str| {
        runtime
            .block_on(
                core.plugin_detail(wonton_protocol::PluginDetailRoute::Installed { id: id.into() }),
            )
            .unwrap()
    };
    for (id, friends) in [
        (ui_fake_plugin_detail::HUB_ID, 1),
        (ui_fake_plugin_detail::BUDGET_ID, 0),
    ] {
        let wonton_protocol::PluginDetailOutcome::Detail { detail } = detail(id) else {
            panic!("{id} must have a fake detail");
        };
        assert_eq!(detail.shares.unwrap().friend_count, friends);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
