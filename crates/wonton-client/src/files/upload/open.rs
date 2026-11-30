use std::fs::File;
use std::io;
use std::os::fd::FromRawFd;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use wonton_l10n::l10n;
use wonton_protocol::{FileFailure, UploadSource};

use crate::files::FilesLink;
use crate::files::api::Problem;
use crate::files::opener::FileOpenError;
use crate::files::store::SourceStamp;
use crate::l10n::{CATALOG, language};

/// 打开原文件。`Opaque` 交给壳，在后台线程上调：壳可以阻塞。
pub(super) async fn open(
    link: &Arc<FilesLink>,
    source: &UploadSource,
) -> Result<(File, SourceStamp), Problem> {
    let source = source.clone();
    let opener = link.opener();
    tokio::task::spawn_blocking(move || {
        let file = match source {
            UploadSource::Path { path } => File::open(&path).map_err(|e| source_error(&e))?,
            UploadSource::Opaque { handle } => {
                let opener = opener.ok_or_else(|| {
                    Problem::Failed(
                        FileFailure::LocalSourceUnavailable,
                        l10n!(CATALOG, language(), "files-upload-no-opener"),
                    )
                })?;
                let fd = opener.open_source(handle).map_err(opener_error)?;
                // 安全性：`FileOpener::open_source` 约定把描述符的所有权交给核心。
                unsafe { File::from_raw_fd(fd) }
            }
        };
        let meta = file.metadata().map_err(|e| source_error(&e))?;
        if !meta.is_file() {
            return Err(Problem::Failed(
                FileFailure::LocalSourceUnavailable,
                l10n!(CATALOG, language(), "files-upload-source-not-file"),
            ));
        }
        let modified_ns = meta
            .modified()
            .ok()
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| {
                u64::try_from(since.as_nanos()).unwrap_or(u64::MAX)
            });
        let stamp = SourceStamp {
            size: meta.len(),
            modified_ns,
        };
        Ok((file, stamp))
    })
    .await
    .map_err(|e| {
        Problem::Failed(
            FileFailure::LocalIo,
            l10n!(
                CATALOG,
                language(),
                "files-upload-open-task-failed",
                reason = e.to_string()
            ),
        )
    })?
}

pub(super) fn source_error(error: &io::Error) -> Problem {
    match error.kind() {
        io::ErrorKind::PermissionDenied => Problem::Failed(
            FileFailure::LocalPermissionDenied,
            l10n!(
                CATALOG,
                language(),
                "files-upload-source-denied",
                reason = error.to_string()
            ),
        ),
        io::ErrorKind::NotFound => Problem::Failed(
            FileFailure::LocalSourceUnavailable,
            l10n!(
                CATALOG,
                language(),
                "files-upload-source-missing",
                reason = error.to_string()
            ),
        ),
        _ => Problem::Failed(
            FileFailure::LocalIo,
            l10n!(
                CATALOG,
                language(),
                "files-upload-source-read",
                reason = error.to_string()
            ),
        ),
    }
}

fn opener_error(error: FileOpenError) -> Problem {
    let reason = match &error {
        FileOpenError::Unavailable { .. } => FileFailure::LocalSourceUnavailable,
        FileOpenError::PermissionDenied { .. } => FileFailure::LocalPermissionDenied,
        FileOpenError::Unexpected { .. } => FileFailure::LocalIo,
    };
    Problem::Failed(reason, error.to_string())
}
