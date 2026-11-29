//! 校验和零碎工具：错误怎么造、标识和时间怎么取。

use wonton_l10n::l10n;
use wonton_protocol::{CoreError, ImageUpload};

use crate::l10n::{CATALOG, language};

pub(super) fn invalid(reason: String) -> CoreError {
    CoreError::InvalidInput { reason }
}

pub(super) fn random_hex() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the OS random source is unavailable");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

pub(super) fn attachment_not_found() -> CoreError {
    invalid(l10n!(CATALOG, language(), "composer-attachment-not-found"))
}

pub(super) fn outgoing_not_found() -> CoreError {
    invalid(l10n!(CATALOG, language(), "composer-outgoing-not-found"))
}

pub(super) fn check_image_type(image: &ImageUpload) -> Result<(), CoreError> {
    if image.mime_type.starts_with("image/") {
        return Ok(());
    }
    Err(invalid(l10n!(
        CATALOG,
        language(),
        "chat-not-image-type",
        file_type = image.mime_type.as_str()
    )))
}

pub(super) fn check_file_name(name: &str) -> Result<(), CoreError> {
    if name.trim().is_empty() {
        return Err(invalid(l10n!(CATALOG, language(), "files-name-required")));
    }
    Ok(())
}
