use super::super::super::languages::Languages;
use super::types::FORMAT;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IndexError {
    /// 索引的格式比核心新：要升级核心。消息不带语言（这里拿不到），给 App 的整句由 [`Self::message`] 按
    /// 请求的语言写（ADR-0043）。
    #[error("{0}")]
    NewerFormat(u32),
    #[error("{0}")]
    Invalid(String),
}

impl IndexError {
    /// 给 App 的整句，按语言写。
    pub(crate) fn message(&self, langs: &Languages) -> String {
        match self {
            Self::NewerFormat(format) => crate::l10n::text(
                langs,
                "plugin-settings-store-index-newer",
                &[
                    ("format", format.to_string().into()),
                    ("supported", FORMAT.to_string().into()),
                ],
            ),
            Self::Invalid(error) => crate::l10n::text(
                langs,
                "plugin-settings-store-index-invalid",
                &[("error", error.as_str().into())],
            ),
        }
    }
}
