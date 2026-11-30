//! 插件包的列出、解析失败按安装时报，以及 `pack` 只打插件包本身。

use super::super::super::package::PluginPackage;
use super::common::*;

#[tokio::test]
async fn lists_the_package_and_warns_about_what_the_store_would_flag() {
    let dir = repo(&compose(UNPINNED, ""));
    let report = run(dir.path(), false).await.unwrap();
    assert_eq!(
        (report.id.as_str(), report.version.as_str()),
        ("app.test", "1.0.0")
    );
    let files: Vec<&str> = report.files.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(files, ["docker-compose.yml", "icon.svg"]);
    assert_eq!(
        report.digest,
        PluginPackage::load_dir(dir.path(), &super::langs())
            .unwrap()
            .digest()
    );
    assert!(report.problems.is_empty(), "{report:?}");
    let [unpinned, unhealthy] = &report.warnings[..] else {
        panic!("{report:?}")
    };
    assert!(
        unpinned.contains("nginx:1.27 isn't pinned by digest"),
        "{unpinned}"
    );
    assert!(unhealthy.contains("has no healthcheck"), "{unhealthy}");
}

#[tokio::test]
async fn a_package_that_does_not_parse_is_reported_like_at_install() {
    let dir = tempfile::tempdir().unwrap();
    let err = run(dir.path(), false).await.unwrap_err();
    let missing = crate::l10n::text(
        &super::langs(),
        "plugin-install-pkg-compose-file",
        &[(
            "error",
            crate::plugin::package_files::FileError::Missing
                .to_string()
                .into(),
        )],
    );
    assert!(err.contains(&missing), "{err}");
    write(
        dir.path(),
        "docker-compose.yml",
        compose(UNPINNED, "").as_bytes(),
    );
    let err = run(dir.path(), false).await.unwrap_err();
    assert!(err.contains("icon.svg"), "{err}");
}

#[test]
fn packing_keeps_only_the_package_and_installs_the_same_digest() {
    let dir = repo(&compose(UNPINNED, ""));
    let package = PluginPackage::load_dir(dir.path(), &super::langs()).unwrap();
    let archive = package.archive();
    let mut packed = tar::Archive::new(archive.as_slice());
    let paths: Vec<String> = packed
        .entries()
        .unwrap()
        .map(|entry| entry.unwrap().path().unwrap().display().to_string())
        .collect();
    assert_eq!(paths, ["docker-compose.yml", "icon.svg"]);
    let uploaded = PluginPackage::from_archive(&archive, &super::langs()).unwrap();
    assert_eq!(uploaded.digest(), package.digest());
}
