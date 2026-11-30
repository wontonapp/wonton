use std::path::PathBuf;

use wonton_protocol::FileFailure;

use super::record::RegistryError;
use super::share_fs::ShareError;
use crate::l10n;
use crate::plugin::hostdir::DirError;
use crate::plugin::languages::Languages;
use crate::plugin::store::StoreError;

/// 文件操作失败：类别加给人看的说明。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}：{message}", kind.as_str())]
pub struct Failure {
    pub kind: FileFailure,
    pub message: String,
}

impl Failure {
    pub fn new(kind: FileFailure, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub(super) fn unknown(langs: &Languages) -> Self {
        Self::new(
            FileFailure::FileUnknown,
            l10n::text(langs, "files-not-found", &[]),
        )
    }

    /// 核心自己的问题（读写不了记录、起不了进程）。
    pub(super) fn internal(message: impl Into<String>) -> Self {
        Self::new(FileFailure::Internal, message)
    }
}

impl From<ShareError> for Failure {
    fn from(e: ShareError) -> Self {
        Self::new(share_kind(&e), e.to_string())
    }
}

/// `ShareError` 的类别。
fn share_kind(e: &ShareError) -> FileFailure {
    match e {
        ShareError::Gone => FileFailure::FileGone,
        ShareError::Refused(_) => FileFailure::PermissionDenied,
        ShareError::NoSpace(_) => FileFailure::StorageFull,
        ShareError::Io(_) => FileFailure::Internal,
    }
}

/// 和 [`From<ShareError>`] 一样，但拿得到请求的语言时，“文件已被移动或删除”按语言说。
pub(super) fn share_failure(e: ShareError, langs: &Languages) -> Failure {
    let message = match &e {
        ShareError::Gone => l10n::text(langs, "files-moved-or-deleted", &[]),
        _ => e.to_string(),
    };
    Failure::new(share_kind(&e), message)
}

impl From<RegistryError> for Failure {
    fn from(e: RegistryError) -> Self {
        tracing::error!(error = %e, "写编号记录失败");
        let full = matches!(
            &e,
            RegistryError::Store(StoreError::Io { source, .. })
                if [rustix::io::Errno::NOSPC, rustix::io::Errno::DQUOT]
                    .map(|full| Some(full.raw_os_error()))
                    .contains(&source.raw_os_error())
        );
        if full {
            return Self::new(FileFailure::StorageFull, e.to_string());
        }
        Self::internal(e.to_string())
    }
}

/// 启动时准备不好文件服务。
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error(transparent)]
    Dir(#[from] DirError),
    #[error("建不了删除文件用的回收槽：{0}")]
    Removal(#[source] ShareError),
    #[error("建立 {path} 失败：{source}")]
    Create {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}
