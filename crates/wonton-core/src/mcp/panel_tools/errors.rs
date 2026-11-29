use super::super::{Bus, ToolFailure};
use crate::l10n;

pub fn storage(error: impl std::fmt::Display) -> ToolFailure {
    ToolFailure::new("storage", error.to_string())
}

pub fn words(bus: &Bus, key: &str, args: &[(&str, wonton_l10n::Arg)]) -> String {
    l10n::text(&bus.owner_languages(), key, args)
}

pub fn refused(refusal: &super::super::Refusal) -> ToolFailure {
    ToolFailure::new(refusal.kind(), refusal.message())
}

pub fn not_pinned(bus: &Bus) -> ToolFailure {
    ToolFailure::new("not_found", words(bus, "panel-pin-not-there", &[]))
}
