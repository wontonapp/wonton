//! 各行为子模块共用：临时目录里的整套安装、写起始状态、跑升级器，以及读状态和副作用。

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use crate::plugin::languages::Languages;

use super::super::CORE_SERVICE;
use super::super::fake_host::{FakeHost, NEW, OLD};
use super::super::state::{self, ImageRef, Layout, UpgradeState};
use super::super::updater;

pub(super) struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) struct Scene {
    _temp: Temp,
    pub(super) layout: Layout,
    pub(super) host: FakeHost,
}

/// 测试没写主人的语言文件：升级器文字按英文（期望值由目录格式化出来）。
pub(super) fn langs() -> Languages {
    Languages::from_header(None)
}

const ENV: &str = "WONTON_CORE_SOURCE=reg/core:stable\nWONTON_CORE_IMAGE=reg/core@sha256:old\n\
                   WONTON_INSTALL_DIR=/opt/wonton\nWONTON_DATA_DIR=/var/lib/wonton\nWONTON_PORT=8480\n\
                   WONTON_TUNNEL_PORT=8482\nWONTON_BASE_DOMAIN=wonton.localhost\n";

/// 旧安装脚本写的 compose 引用：渠道标签，会跟着渠道移走。
pub(super) const TAG: &str = "reg/core:stable";

pub(super) fn scene() -> Scene {
    scene_with(ENV, OLD)
}

/// 装在渠道标签上的机器。
pub(super) fn tagged_scene() -> Scene {
    scene_with(&ENV.replace(OLD, TAG), TAG)
}

fn scene_with(env: &str, running: &str) -> Scene {
    let root =
        std::env::temp_dir().join(format!("wonton-updater-{}", crate::secret::random_token()));
    let layout = Layout {
        install_dir: root.join("opt"),
        data_dir: root.join("data"),
    };
    fs::create_dir_all(&layout.install_dir).unwrap();
    fs::create_dir_all(layout.core_dir()).unwrap();
    fs::write(layout.env_path(), env).unwrap();
    fs::write(layout.install_dir.join("compose.yaml"), "compose of old").unwrap();
    fs::write(layout.core_dir().join("devices.json"), "paired before").unwrap();
    let host = FakeHost::installed(&layout);
    if running != OLD {
        let mut world = host.world();
        let old = world.images.get(OLD).cloned().unwrap();
        world.images.insert(running.to_owned(), old);
        let core = world
            .containers
            .iter_mut()
            .find(|c| c.service == CORE_SERVICE)
            .unwrap();
        core.image = running.to_owned();
    }
    let scene = Scene {
        _temp: Temp(root),
        layout,
        host,
    };
    scene.begin_from(running, "sha256:old", "0.1.0", Vec::new());
    scene
}

impl Scene {
    pub(super) fn begin(&self, migrates: Vec<String>) {
        self.begin_from(OLD, "sha256:old", "0.1.0", migrates);
    }

    fn begin_from(&self, from: &str, digest: &str, version: &str, migrates: Vec<String>) {
        let image = |image: &str, digest: &str, version: &str, image_id: Option<&str>| ImageRef {
            image: image.to_owned(),
            digest: Some(digest.to_owned()),
            version: Some(version.to_owned()),
            image_id: image_id.map(str::to_owned),
        };
        let fresh = UpgradeState::new(
            "u1".to_owned(),
            image(from, digest, version, Some("id-0.1.0")),
            image(NEW, "sha256:new", "0.2.0", None),
            migrates,
            self.host.now.load(std::sync::atomic::Ordering::SeqCst),
        );
        state::save(&self.layout.state_path(), &fresh, &langs()).unwrap();
    }

    pub(super) async fn run(&self) {
        updater::run(
            &self.host,
            self.layout.clone(),
            langs(),
            Duration::from_secs(180),
        )
        .await
        .unwrap();
    }

    /// 跑到主机上设好的停住的地方，升级器在那一刻没了。
    pub(super) async fn run_until_killed(&self) {
        tokio::select! {
            result = self.run() => panic!("没有走到要停的地方：{result:?}"),
            () = self.host.stalled.notified() => {}
        }
    }

    pub(super) fn state(&self) -> UpgradeState {
        state::load(&self.layout.state_path(), &langs())
            .unwrap()
            .unwrap()
    }

    pub(super) fn env_image(&self) -> String {
        let text = fs::read_to_string(self.layout.env_path()).unwrap();
        let image = text
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix("WONTON_CORE_IMAGE="));
        image.unwrap().to_owned()
    }

    pub(super) fn compose(&self) -> String {
        fs::read_to_string(self.layout.install_dir.join("compose.yaml")).unwrap()
    }

    pub(super) fn backup_dir(&self) -> PathBuf {
        self.layout.backup_root().join("sha256:old")
    }

    /// 升级期间写了东西：回滚后要退掉。
    pub(super) fn write_during_upgrade(&self) {
        fs::write(self.layout.core_dir().join("devices.json"), "paired during").unwrap();
    }
}

pub(super) fn devices(scene: &Scene) -> String {
    fs::read_to_string(scene.layout.core_dir().join("devices.json")).unwrap()
}
