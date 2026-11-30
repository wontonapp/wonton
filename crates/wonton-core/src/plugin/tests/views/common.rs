//! 各行为子模块共用的夹具：可换图标的相册示例包、英文请求语言和测试图标。

use super::super::super::languages::Languages;
use super::super::super::package::PluginPackage;
use super::super::super::package_files::PackageFiles;
use super::super::package;

pub(crate) const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="#22aa66"/></svg>"##;
pub(crate) const TAB_ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="4" y="4" width="16" height="16" fill="#000000"/></svg>"##;
pub(crate) const TAB_ICON_SELECTED: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="#000000"/></svg>"##;

pub(crate) fn photos(icon: &str) -> PluginPackage {
    let yaml = package(
        "  web:\n    image: nginx:1.27",
        "  icon: icon.svg\n  subtitle: {zh: 手机相册备份, en: Phone Photo Backup}\n  \
         tags: {zh: [相册, AI], en: [Photos, AI]}\n  author: {name: Example}\n  \
         release_notes: {zh: 第一版, en: First release}\n  requirements: {memory: 2G}\n  permissions: []",
    )
    .replace("id: app.test", "id: app.photos")
    .replace("{zh: 测试, en: Test}", "{zh: 相册, en: Photos}");
    let files = PackageFiles::from([("icon.svg".to_owned(), icon.as_bytes().to_vec())]);
    PluginPackage::with_files(&yaml, files, &super::langs()).unwrap()
}

pub(crate) fn english() -> Languages {
    Languages::from_header(Some("en-US"))
}
