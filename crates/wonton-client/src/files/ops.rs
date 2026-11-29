//! 不落在某条传输上的核心调用：失败写进列表；缩略图和播放地址的错误换成壳认得的类别。

use std::future::Future;
use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::{CoreError, FileFailure, FileId, FileOperation, FileProblem};

use super::FilesLink;
use super::api::{Api, Problem};
use crate::l10n::{CATALOG, language};

impl FilesLink {
    /// 在后台做一个不落在某条传输上的操作，失败时把原因放进列表。这种操作没有进度，断了不重试：主人看到说明后自己再点一次。
    pub(super) fn operate<F, Fut>(self: &Arc<Self>, operation: FileOperation, id: FileId, op: F)
    where
        F: FnOnce(Api, FileId) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), Problem>> + Send,
    {
        let link = self.clone();
        self.runtime.spawn(async move {
            let done = match Api::connect(&link.home) {
                Ok(api) => op(api, id.clone()).await,
                Err(problem) => Err(problem),
            };
            if let Err(problem) = done {
                let (reason, message) = problem.into_parts();
                let failed = match operation {
                    FileOperation::Delete => "files-delete-failed",
                    FileOperation::SendToDevices => "files-send-failed",
                    FileOperation::GrantToRoom => "files-grant-failed",
                    FileOperation::Play => "files-play-failed",
                };
                link.store.set_problem(Some(FileProblem {
                    operation,
                    file: id.clone(),
                    reason,
                    message: l10n!(
                        CATALOG,
                        language(),
                        failed,
                        id = id.to_string(),
                        message = message
                    ),
                }));
            }
        });
    }

    pub(crate) async fn thumbnail(&self, id: FileId) -> Result<Vec<u8>, CoreError> {
        let api = Api::connect(&self.home).map_err(core_error)?;
        api.thumbnail(&id).await.map_err(core_error)
    }

    pub(crate) async fn stream_url(&self, id: FileId) -> Result<String, CoreError> {
        if self.home.view().proxy.is_none() {
            return Err(CoreError::TransportUnavailable {
                reason: l10n!(CATALOG, language(), "files-api-not-connected"),
            });
        }
        self.stream.url(&self.home, &id).await
    }
}

fn core_error(problem: Problem) -> CoreError {
    let (kind, reason) = problem.into_parts();
    match kind {
        FileFailure::TransportUnavailable => CoreError::TransportUnavailable { reason },
        FileFailure::Unauthenticated => CoreError::Unauthorized { reason },
        // 登录有效，只是这个文件不让看：不能说成要重新配对。
        FileFailure::NotShared | FileFailure::PermissionDenied => CoreError::Forbidden { reason },
        FileFailure::FileUnknown
        | FileFailure::FileExpired
        | FileFailure::FileGone
        | FileFailure::NotViewable
        | FileFailure::InvalidInput => CoreError::InvalidInput { reason },
        _ => CoreError::Upstream { reason },
    }
}
