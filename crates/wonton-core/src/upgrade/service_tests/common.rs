//! 各行为子模块共用：临时目录里的整套安装、起始状态，以及伪造的主机、采样场景。

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use wonton_protocol::{CoreUpgradeCheck, CoreUpgradePhase as Phase};

use crate::plugin::languages::Languages;

use super::super::fake_host::{FakeHost, NEW, OLD};
use super::super::host::ContainerInfo;
use super::super::service::{UpgradeConfig, Upgrades};
use super::super::state::{self, ImageRef, Layout, UpgradeState};

pub(super) const SOURCE: &str = "reg/core:stable";

pub(super) struct Scene {
    root: PathBuf,
    pub(super) layout: Layout,
    pub(super) host: Arc<FakeHost>,
    pub(super) upgrades: Arc<Upgrades>,
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub(super) fn config(layout: &Layout) -> UpgradeConfig {
    UpgradeConfig {
        source: Some(SOURCE.to_owned()),
        install_dir: Some(layout.install_dir.clone()),
        data_dir: layout.data_dir.clone(),
        core_container: Some("wonton-core".to_owned()),
        has_instance: false,
    }
}

/// 测试没写主人的语言文件：后台文字按英文（期望值都由目录格式化出来）。
pub(super) fn langs() -> Languages {
    Languages::from_header(None)
}

pub(super) fn scene() -> Scene {
    let root =
        std::env::temp_dir().join(format!("wonton-upgrades-{}", crate::secret::random_token()));
    let layout = Layout {
        install_dir: root.join("opt"),
        data_dir: root.join("data"),
    };
    fs::create_dir_all(layout.upgrade_dir()).unwrap();
    let host = Arc::new(FakeHost::installed(&layout));
    host.world()
        .registry
        .insert(SOURCE.to_owned(), "sha256:new".to_owned());
    let upgrades = Arc::new(Upgrades::new(config(&layout), host.clone()));
    Scene {
        root,
        layout,
        host,
        upgrades,
    }
}

pub(super) fn in_progress(phase: Phase, now: u64) -> UpgradeState {
    let image = |image: &str, digest: &str| ImageRef {
        image: image.to_owned(),
        digest: Some(digest.to_owned()),
        version: None,
        image_id: None,
    };
    let mut state = UpgradeState::new(
        "u1".to_owned(),
        image(OLD, "sha256:old"),
        image(NEW, "sha256:new"),
        Vec::new(),
        now,
    );
    state.enter(phase, now);
    state
}

impl Scene {
    pub(super) fn now(&self) -> u64 {
        self.host.now.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub(super) fn write_state(&self, state: &UpgradeState) {
        state::save(&self.layout.state_path(), state, &langs()).unwrap();
    }

    pub(super) fn state(&self) -> UpgradeState {
        state::load(&self.layout.state_path(), &langs())
            .unwrap()
            .unwrap()
    }

    pub(super) fn updater(&self, running: bool, restart_disabled: bool) {
        self.host.world().updater = Some(ContainerInfo {
            image_id: "id-core".to_owned(),
            config_image: "id-core".to_owned(),
            running,
            restart_disabled,
        });
    }

    /// 查新版本，把 [`NEW`] 预下载好。
    pub(super) async fn ready(&self) {
        self.upgrades.check_now(false).await;
        let status = self.upgrades.status(&langs()).await.unwrap();
        assert!(
            matches!(status.check, CoreUpgradeCheck::Ready { .. }),
            "{:?}",
            status.check
        );
    }

    pub(super) fn frozen(&self) -> bool {
        *self.upgrades.frozen().borrow()
    }
}
