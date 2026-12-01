use super::super::bot_avatars;
use super::*;
use wonton_protocol::ChatForm;

/// `bot`、`bots` 和 `agent.protocol: matrix` 都以 Bot 身份收发消息，必须申请 `matrix.bot`。
pub(super) fn validate_bots(manifest: &Manifest) -> Result<(), ManifestError> {
    bot_avatars::validate_manifest(manifest)?;
    if manifest
        .bot
        .as_ref()
        .is_some_and(|bot| bot.chat_layout == ChatForm::Other)
    {
        return Err(ManifestError::Invalid(
            "bot.chat_layout 只能是 bubbles 或 document".to_owned(),
        ));
    }
    let wants_bot = [
        ("bot", manifest.bot.is_some()),
        ("bots", manifest.bots.is_some()),
        (
            "agent.protocol: matrix",
            manifest.agent.as_ref().map(|a| a.protocol) == Some(AgentProtocol::Matrix),
        ),
    ];
    if let Some((field, _)) = wants_bot.iter().find(|(_, declared)| *declared)
        && !manifest.permissions.contains(&Permission::MatrixBot)
    {
        return Err(ManifestError::Invalid(format!(
            "声明了 {field} 就必须申请 matrix.bot 权限"
        )));
    }
    let Some(bots) = &manifest.bots else {
        return Ok(());
    };
    let mut seen = std::collections::BTreeSet::new();
    if bots.services.is_empty() || !bots.services.iter().all(|s| seen.insert(s)) {
        return Err(ManifestError::Invalid(
            "bots.services 至少一项，且不能重复".to_owned(),
        ));
    }
    // 局域网端口按服务开在宿主上：Bot 服务每个 Bot 一组容器，同一端口会互相冲突。
    if let Some(lan) = &manifest.lan {
        for port in &lan.ports {
            if bots.services.contains(&port.service) {
                return Err(ManifestError::Invalid(format!(
                    "network.lan 的服务 {} 是 Bot 服务：每个 Bot 一组容器，端口开不了，换全插件一份的服务",
                    port.service
                )));
            }
        }
    }
    Ok(())
}
