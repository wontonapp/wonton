//! 各行为子模块共用的夹具：带一次性 `init` 的清单、容器退出状态、单插件视图的取出。

use super::*;

/// `init` 是一次性服务，`app` 等它以 0 退出后启动。
pub(super) fn with_init(app_extra: &str) -> String {
    package(
        &format!(
            "  init:\n    image: busybox\n    network_mode: none\n    restart: 'no'\n  \
             app:\n    image: nginx\n    depends_on:\n      init: {{condition: service_completed_successfully}}\n{app_extra}"
        ),
        "  permissions: []",
    )
}

pub(super) fn exited(code: i64) -> Value {
    json!({"Status": "exited", "Running": false, "ExitCode": code})
}

pub(super) fn only(views: Vec<PluginView>) -> (PluginStatus, Option<Health>) {
    let [view] = <[PluginView; 1]>::try_from(views).expect("只有一个插件");
    (view.status, view.health)
}
