//! 上限测试的共用夹具：造插件包、在假宿主上起管理器、读容器配置和记录。

use super::*;

pub(in super::super) const GIB: i64 = 1 << 30;

pub(in super::super) fn plugin(service: &str, requirements: &str) -> String {
    package(
        &format!("  web:\n    image: example/web\n{service}"),
        &format!("  permissions: []\n{requirements}"),
    )
}

pub(in super::super) fn host_config(docker: &FakeDocker) -> Value {
    docker
        .created(&container_name("app-test", "web"))
        .expect("容器已创建")["HostConfig"]
        .clone()
}

pub(in super::super) async fn manager_on(
    host: &FakeHost,
) -> (FakeDocker, PluginManager, tempfile::TempDir) {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let manager = manager_with(engine, &dir).with_host(host.paths());
    (docker, manager, dir)
}

pub(in super::super) fn limits(memory: u64, cpu_percent: u32) -> wonton_protocol::PluginLimits {
    wonton_protocol::PluginLimits {
        memory: Some(memory),
        cpu_percent: Some(cpu_percent),
    }
}

/// 只调内存：CPU 恢复默认（`cpu_percent: None`）。
pub(in super::super) fn memory_only(memory: u64) -> wonton_protocol::PluginLimits {
    wonton_protocol::PluginLimits {
        memory: Some(memory),
        cpu_percent: None,
    }
}

/// OOM 事件是广播：监听建立前的会错过，等到通知出现为止，每轮重发。
pub(in super::super) async fn wait_for_notice(
    docker: &FakeDocker,
    m: &Arc<PluginManager>,
    id: &PluginId,
    container: &str,
) -> Vec<String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        docker.emit_oom(container);
        let texts: Vec<String> = m
            .installed_plugin(id, &Default::default())
            .map(|p| p.notices.into_iter().map(|n| n.text).collect())
            .unwrap_or_default();
        if !texts.is_empty() || std::time::Instant::now() > deadline {
            return texts;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub(in super::super) fn only(views: Vec<PluginView>) -> PluginView {
    let [view] = <[PluginView; 1]>::try_from(views).expect("只有一个插件");
    view
}

pub(in super::super) fn record_of(dir: &tempfile::TempDir, id: &PluginId) -> InstalledRecord {
    Store::open(dir.path().join("plugins"))
        .unwrap()
        .load(id)
        .unwrap()
        .expect("记录已写入")
}
