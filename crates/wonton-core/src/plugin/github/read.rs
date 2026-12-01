//! 读响应体：超过上限就停，不把整个大文件收进内存。

use super::super::languages::Languages;
use super::GitHubError;
use super::errors::unavailable;
use crate::l10n;

/// `ls-refs` 的响应最多这么大：一个 tag 一行，几万个 tag 也用不到。
pub(super) const MAX_REFS_BYTES: u64 = 4 << 20;

fn read_what(langs: &Languages) -> String {
    l10n::text(langs, "plugin-settings-github-read-what", &[])
}

pub(super) async fn read_limited(
    mut response: reqwest::Response,
    max: u64,
    langs: &Languages,
) -> Result<Vec<u8>, GitHubError> {
    let too_big = || {
        GitHubError::TooBig(l10n::text(
            langs,
            "plugin-settings-github-too-big",
            &[("max", format!("{}", max.div_ceil(1024)).into())],
        ))
    };
    if response.content_length().is_some_and(|len| len > max) {
        return Err(too_big());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| unavailable(&read_what(langs), &e, langs))?
    {
        body.extend_from_slice(&chunk);
        if body.len() as u64 > max {
            return Err(too_big());
        }
    }
    Ok(body)
}
