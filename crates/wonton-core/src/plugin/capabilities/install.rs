use super::catalog::lookup;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::Manifest;

/// 还装不了的依赖形态：托管能力只由静态网页兑现，容器插件要它没人给。`models` 已由模型网关兑现。
pub fn unsupported_model_dependency(
    manifest: &Manifest,
    langs: &Languages,
) -> Result<(), crate::plugin::install_error::InstallError> {
    // 托管能力（ADR-0080）只由静态网页兑现：容器插件要它没人给。
    let hosted_for_container = |name: &String| {
        manifest.runtime != crate::plugin::manifest::Runtime::StaticWeb
            && lookup(name).is_some_and(|capability| capability.hosted.is_some())
    };
    if !manifest
        .requires
        .iter()
        .chain(&manifest.wants)
        .any(hosted_for_container)
    {
        return Ok(());
    }
    Err(crate::plugin::install_error::InstallError::Unsupported(
        crate::l10n::text(langs, "plugin-install-capability-deps-unsupported", &[]),
    ))
}
