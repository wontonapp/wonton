//! Bot 的名字和资料：Bot 名校验、显示名、头像、Matrix 用户名。

use super::super::languages::Languages;
use super::super::manager::InstallError;
use super::super::manifest::{LocalizedText, Manifest, PluginId};
use super::super::package::PluginPackage;
use super::super::package_files;
use crate::matrix::Avatar;

/// Bot 名（插件规范 `WONTON_BOT_NAME`）：小写字母、数字和单个 `-`，以字母或数字开头，最长 32 个字符。
pub fn check_bot_name(bot: &str) -> Result<(), String> {
    let valid = !bot.is_empty()
        && bot.len() <= 32
        && bot.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        });
    if valid {
        Ok(())
    } else {
        Err("Bot 名只能有小写字母、数字和单个 -".to_owned())
    }
}

/// 中文优先，没有中文时用英文。清单的 `title` 和 `bot.display_name` 都要求两种语言都有。
fn pick(text: &LocalizedText) -> Option<&str> {
    ["zh", "en"]
        .iter()
        .find_map(|lang| text.get(*lang))
        .map(String::as_str)
}

/// 显示名：`bot.display_name`，没写时用插件的 `title`。
pub(super) fn display_name(manifest: &Manifest) -> String {
    manifest
        .bot
        .as_ref()
        .and_then(|b| b.display_name.as_ref())
        .and_then(pick)
        .or_else(|| pick(&manifest.title))
        .unwrap_or(manifest.id.as_str())
        .to_owned()
}

/// `bot.avatar` 指向的插件包里的文件，和按扩展名定的类型。
pub(super) fn avatar<'a>(
    package: &'a PluginPackage,
    langs: &Languages,
) -> Result<Option<Avatar<'a>>, InstallError> {
    let Some(raw) = package
        .manifest
        .bot
        .as_ref()
        .and_then(|b| b.avatar.as_ref())
    else {
        return Ok(None);
    };
    let path = package_files::normalize(raw).map_err(InstallError::Invalid)?;
    let (filename, data) = package.files().get_key_value(&path).ok_or_else(|| {
        InstallError::Invalid(crate::l10n::text(
            langs,
            "plugin-settings-bot-avatar-missing",
            &[("path", path.as_str().into())],
        ))
    })?;
    let extension = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    let content_type = match extension.as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => {
            return Err(InstallError::Invalid(crate::l10n::text(
                langs,
                "plugin-settings-bot-avatar-type",
                &[("path", path.as_str().into())],
            )));
        }
    };
    let filename = filename.rsplit('/').next().unwrap_or(filename);
    Ok(Some(Avatar {
        content_type,
        filename,
        data,
    }))
}

/// Bot 的 Matrix 用户名：默认 Bot 是插件 `id` 的最后一段，其余是 `<最后一段>-<Bot 名>`。
pub(super) fn bot_localpart(id: &PluginId, bot: &str) -> String {
    let last = id.as_str().rsplit('.').next().unwrap_or(id.as_str());
    if bot == super::super::bot_services::DEFAULT_BOT {
        return last.to_owned();
    }
    format!("{last}-{bot}")
}
