//! 打开压缩包：gzip 先解开；zip 留到最后再打开要找的项。

use std::io::{Cursor, Read};

use super::super::languages::Languages;
use super::Archive;
use super::detect::{GZIP_MAGIC, ZIP_EMPTY_MAGIC, ZIP_MAGIC};
use crate::l10n::text;

/// tar.gz 解开后最多这么大：tar 要顺着读才找得到文件，只能先解开。
pub(super) const MAX_UNPACKED_BYTES: u64 = 64 << 20;

pub(super) enum Format {
    Tar(Vec<u8>),
    Zip(Vec<u8>),
}

impl Archive {
    pub fn open(body: &[u8]) -> Result<Self, String> {
        let format = if body.starts_with(GZIP_MAGIC) {
            let mut tar = Vec::new();
            flate2::read::GzDecoder::new(body)
                .take(MAX_UNPACKED_BYTES + 1)
                .read_to_end(&mut tar)
                .map_err(|e| format!("can't decompress gzip: {e}"))?;
            if tar.len() as u64 > MAX_UNPACKED_BYTES {
                return Err(format!(
                    "unpacks to more than {} MiB",
                    MAX_UNPACKED_BYTES >> 20
                ));
            }
            Format::Tar(tar)
        } else if body.starts_with(ZIP_MAGIC) || body.starts_with(ZIP_EMPTY_MAGIC) {
            Format::Zip(body.to_vec())
        } else {
            Format::Tar(body.to_vec())
        };
        Ok(Self { format })
    }
}

pub(super) fn open_zip<'a>(
    zip: &'a [u8],
    langs: &Languages,
) -> Result<zip::ZipArchive<Cursor<&'a [u8]>>, String> {
    zip::ZipArchive::new(Cursor::new(zip)).map_err(|e| {
        text(
            langs,
            "plugin-install-arch-zip-read-failed",
            &[("error", e.to_string().into())],
        )
    })
}
