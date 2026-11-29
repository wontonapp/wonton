//! 导出的媒体操作没做成时给壳的错误。

use super::super::task::MediaFailure;

/// 导出的媒体操作没做成：原因的类别照核心给的，壳按类别出字。
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Error), uniffi::export(Display))]
pub enum MediaError {
    #[error("{}", .failure.message)]
    Failed { failure: MediaFailure },
}

impl From<MediaFailure> for MediaError {
    fn from(failure: MediaFailure) -> Self {
        Self::Failed { failure }
    }
}
