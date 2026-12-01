use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use wonton_l10n::l10n;
use wonton_protocol::{FileFailure, FileId};

use crate::files::api::{Api, Problem, checked, header, interrupted};
use crate::files::store::SourceStamp;
use crate::l10n::{CATALOG, language};

/// 创建上传。创建时不带字节：回答丢了的话，编号也跟着丢，核心会作废没人认领的上传。
pub(super) async fn create(
    api: &Api,
    name: &str,
    mime_type: Option<&str>,
    stamp: SourceStamp,
) -> Result<FileId, Problem> {
    let mut metadata = format!("filename {}", STANDARD.encode(name));
    if let Some(mime_type) = mime_type {
        metadata.push_str(&format!(",filetype {}", STANDARD.encode(mime_type)));
    }
    let response = api
        .uploads()
        .header("Upload-Length", stamp.size)
        .header("Upload-Metadata", metadata)
        .send()
        .await
        .map_err(interrupted)?;
    let response = checked(response).await?;
    let file = header(response.headers(), "location")
        .and_then(|location| location.rsplit('/').next())
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| {
            Problem::Failed(
                FileFailure::Protocol,
                l10n!(CATALOG, language(), "files-upload-create-no-location"),
            )
        })?;
    Ok(file)
}
