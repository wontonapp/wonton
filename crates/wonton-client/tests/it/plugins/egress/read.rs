//! 读当前设置：没有代理就没有路径，读失败保留上次的。

use super::*;

#[tokio::test]
async fn no_proxy_has_no_paths_and_a_failed_read_says_why() {
    let rig = Rig::new().await;
    let current = opened(&rig, &unset()).await;
    assert_eq!(current.plugin_path, None);
    assert_eq!(current.address, "");

    rig.core
        .answer(Method::GET, PATH, core_error(500, "docker", "Docker 出错"));
    rig.app
        .dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshEgressProxy,
        })
        .unwrap();
    let view = rig
        .wait_for(|view| view.egress.load_problem.is_some())
        .await;
    assert_eq!(
        view.egress.load_problem.unwrap().reason,
        PluginFailure::Upstream
    );
    assert!(view.egress.current.is_some(), "显示上次取到的");
}
