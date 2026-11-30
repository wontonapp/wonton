use reqwest::Method;
use wonton_l10n::l10n;
use wonton_protocol::{FileFailure, FileId};

use crate::files::api::{Api, Problem, checked, header, interrupted, pausable};
use crate::l10n::{CATALOG, language};

/// `HEAD` 的回答。
pub(super) struct Offset {
    pub(super) offset: u64,
    pub(super) length: Option<u64>,
}

impl Offset {
    pub(super) async fn query(api: &Api, file: &FileId) -> Result<Self, Problem> {
        let response = api
            .tus(Method::HEAD, &Api::upload_path(file))
            .send()
            .await
            .map_err(interrupted)?;
        let response = checked(response).await.map_err(pausable)?;
        let number = |name| header(response.headers(), name).and_then(|v| v.parse().ok());
        let offset = number("upload-offset").ok_or_else(|| {
            Problem::Failed(
                FileFailure::Protocol,
                l10n!(CATALOG, language(), "files-upload-head-no-offset"),
            )
        })?;
        Ok(Self {
            offset,
            length: number("upload-length"),
        })
    }

    pub(super) fn complete(&self) -> bool {
        self.length == Some(self.offset)
    }
}
