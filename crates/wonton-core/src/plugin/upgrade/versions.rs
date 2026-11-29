use super::super::github_source::Origin;
use super::super::languages::Languages;
use super::super::package::PluginPackage;
use super::super::store::InstalledRecord;
use wonton_protocol::CardLine;

/// 这个包在哪里来的，给主人看。
fn origin_label(origin: Option<&Origin>, langs: &Languages) -> String {
    // 同一个仓库可以直接装，也可以经索引装，只写提供方的话换来源的提示前后一样。
    origin.map_or_else(
        || crate::l10n::text(langs, "plugin-settings-upgrade-origin-upload", &[]),
        |o| {
            o.via_index().map_or_else(
                || o.provider(),
                |via| {
                    crate::l10n::text(
                        langs,
                        "plugin-settings-upgrade-origin-index",
                        &[("via", via.into())],
                    )
                },
            )
        },
    )
}

/// 装着的和这个包来自同一个地方：以后按同一个来源提示升级。
pub(super) fn same_source(record: &InstalledRecord, package: &PluginPackage) -> bool {
    let place = |o: &Origin| (o.repo.clone(), o.index.clone());
    record.origin.as_ref().map(place) == package.origin.as_ref().map(place)
}

/// 主人主动换版本时要醒目提示的：比装着的旧、来源变了。
pub(super) fn chosen_warnings(
    record: &InstalledRecord,
    package: &PluginPackage,
    langs: &Languages,
) -> Vec<CardLine> {
    let warning = |text: String| CardLine {
        text,
        emphasis: true,
    };
    let mut warnings = Vec::new();
    let version = &package.manifest.version;
    if older(version, &record.version) {
        warnings.push(warning(crate::l10n::text(
            langs,
            "plugin-settings-upgrade-older",
            &[("version", record.version.as_str().into())],
        )));
    }
    if !same_source(record, package) {
        warnings.push(warning(crate::l10n::text(
            langs,
            "plugin-settings-upgrade-source-changed",
            &[
                ("old", origin_label(record.origin.as_ref(), langs).into()),
                ("new", origin_label(package.origin.as_ref(), langs).into()),
            ],
        )));
    }
    warnings
}

/// `new` 比 `installed` 旧。读不懂版本号的不算：只有说得清才提示。
fn older(new: &str, installed: &str) -> bool {
    match (
        semver::Version::parse(new),
        semver::Version::parse(installed),
    ) {
        (Ok(new), Ok(installed)) => new < installed,
        _ => false,
    }
}

/// `new` 比 `installed` 新，而且是正式版本。读不懂版本号的不算：只升不降，说不清就不升。
pub(crate) fn newer(new: &str, installed: &str) -> bool {
    match (
        semver::Version::parse(new),
        semver::Version::parse(installed),
    ) {
        (Ok(new), Ok(installed)) => new.pre.is_empty() && new > installed,
        _ => false,
    }
}

/// 按提交装的固定在那个提交上，不检查新版本。
pub(crate) fn pinned(record: &InstalledRecord) -> bool {
    record.origin.as_ref().is_some_and(|o| o.tag.is_none())
}
