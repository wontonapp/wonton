//! 页面订阅：首份状态、变更和取消。

use super::*;

#[tokio::test]
async fn pages_subscription_reports_current_changes_and_cancel() {
    let rig = Rig::new().await;
    let subscription = rig.app.subscribe_pages();
    let first = tokio::time::timeout(Duration::from_secs(5), subscription.next())
        .await
        .expect("页面订阅没有返回首份状态")
        .expect("页面核心已释放");
    assert_eq!(first, rig.app.pages());
    assert!(first.stack.is_empty(), "启动时栈是空的");

    // 打开一个页面：订阅给出带它的新状态。
    let plugin_id = "app.sub";
    rig.core.set_lists(vec![vec![web_plugin(
        plugin_id,
        PluginState::Running {
            health: PluginHealth::Healthy,
        },
        vec![page("home")],
    )]]);
    rig.connected().await;
    wait_pages(&rig, |_view| rig.app.plugins().installed.is_some()).await;
    let page_tab = tab(plugin_id, Some("home"));
    rig.app
        .dispatch(Action::Pages {
            action: wonton_protocol::PageAction::OpenPage {
                tab: page_tab.clone(),
            },
        })
        .unwrap();
    let changed = tokio::time::timeout(Duration::from_secs(5), subscription.next())
        .await
        .expect("页面订阅没有返回变更")
        .expect("页面核心已释放");
    assert!(changed.stack.iter().any(|open| open.tab == page_tab));

    subscription.cancel();
    assert!(subscription.next().await.is_none());
}
