use super::*;

pub(in crate::plugin) fn require_locales(
    field: &'static str,
    text: &LocalizedText,
) -> Result<(), ManifestError> {
    if text.is_empty() || text.values().any(|value| value.trim().is_empty()) {
        return Err(ManifestError::MissingLocale { field });
    }
    Ok(())
}
