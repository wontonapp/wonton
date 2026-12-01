use super::super::{Bus, ToolFailure};
use super::catalog::official;
use crate::plugin::render::dry_run;
use crate::plugin::{InstallError, PluginPackage};

/// 不需要主人确认就能做的检查：官方索引里有没有、装没装、这台主机放不放得下、插件包取不取得到、合不合法。
/// 文字都从“没有装上”说起：模型先读到结论，再读哪一步、为什么、能做什么。
pub(in crate::mcp) async fn installable(bus: &Bus, id: &str) -> Result<PluginPackage, ToolFailure> {
    let (listed, _) = official(bus).await?;
    let listed = listed
        .iter()
        .find(|l| l.manifest.id.as_str() == id)
        .ok_or_else(|| {
            ToolFailure::new(
                "not_found",
                format!(
                    "没有装上 {id}：官方索引里没有它。用 wonton__search_catalog 找到正确的 ID 再装"
                ),
            )
        })?;
    let manifest = &listed.manifest;
    if bus.plugins.is_installed(&manifest.id) {
        return Err(ToolFailure::new(
            "conflict",
            format!("{id} 已经装了，不用再装"),
        ));
    }
    let langs = bus.plugins.owner_languages();
    bus.plugins
        .fits_host(manifest, &langs)
        .await
        .map_err(|e| ToolFailure::new(e.kind(), format!("没有装上 {id}（{}）：{e}", e.kind())))?;
    let package = bus.plugins.official_package(listed).await.map_err(|e| {
        let mut message = format!("没有装上 {id}（{}）：{e}", e.kind());
        if e.kind() == "source_unavailable" {
            message.push_str("。可能是连插件源慢，稍后再让我试一次");
        }
        ToolFailure::new(e.kind(), message)
    })?;
    dry_run(&package, &langs)
        .map_err(InstallError::from)
        .map_err(|e| ToolFailure::new(e.kind(), format!("没有装上 {id}（{}）：{e}", e.kind())))?;
    Ok(package)
}
