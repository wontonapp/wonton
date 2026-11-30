//! 各行为子模块共用的夹具：临时插件仓库、compose 组装，以及在本进程跑检查。

use std::fs;
use std::io::Cursor;
use std::path::Path;

use image::{ImageFormat, Rgba, RgbaImage};

use super::super::super::check::{Report, check};
use super::super::super::image_worker::ImageWorker;
use super::super::package;
use super::super::views::ICON;

pub(crate) const UNPINNED: &str = "  web:\n    image: nginx:1.27";

pub(crate) fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    RgbaImage::from_pixel(width, height, Rgba([20, 120, 220, 255]))
        .write_to(&mut out, ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

pub(crate) fn tab_png() -> Vec<u8> {
    let mut image = RgbaImage::from_pixel(256, 256, Rgba([0, 0, 0, 0]));
    for x in 64..192 {
        for y in 64..192 {
            image.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
    }
    let mut out = Cursor::new(Vec::new());
    image.write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

pub(crate) fn write(dir: &Path, path: &str, data: &[u8]) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

pub(crate) fn compose(services: &str, extra: &str) -> String {
    package(
        services,
        &format!("  icon: icon.svg\n  screenshots: [shots/1.png]\n  permissions: []\n{extra}"),
    )
}

/// 单元测试里在本进程处理图片；起子进程的检查在 `tests/image_worker.rs`。
pub(crate) async fn run(dir: &Path, official: bool) -> Result<Report, String> {
    check(dir, official, &ImageWorker::in_process()).await
}

/// 插件仓库：插件包（compose 和图标），加上不属于插件包的 README 和截图。
pub(crate) fn repo(compose: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "docker-compose.yml", compose.as_bytes());
    write(dir.path(), "icon.svg", ICON.as_bytes());
    write(dir.path(), "shots/1.png", &png(1600, 1000));
    write(dir.path(), "README.md", b"# Test\n");
    write(dir.path(), "NOTICE", b"source and license\n");
    dir
}
