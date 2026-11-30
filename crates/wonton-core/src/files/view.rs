use wonton_protocol::FileFailure;

use super::Files;
use super::error::Failure;
use super::limits::MAX_TEXT_PREVIEW_BYTES;
use super::record::FileRecord;
use super::thumbnails::{Scale, thumbnail_read_timed_out, too_big_for_parsing};
use crate::l10n;
use crate::plugin::image_worker::ImageError;
use crate::plugin::languages::Languages;

/// 文本预览的结果（[`Files::text_preview`]）：开头的内容和截断信息。
pub struct TextHead {
    pub content: String,
    /// 文件总大小；拿不到时为空，结果里如实说未知。
    pub total: Option<u64>,
    /// 实际读到的字节数。
    pub read: usize,
    pub truncated: bool,
}

/// 从 PDF 抽出来的文字（[`Files::pdf_text`]）。
pub struct PdfText {
    pub text: String,
    /// 文字里读到第几页（空白页也算读过）。
    pub pages_read: u32,
    pub pages_total: u32,
    pub truncated: bool,
}

/// 视频的时长和分辨率（[`Files::video_info`]）。
pub struct VideoMeta {
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
}

impl Files {
    /// 缩略图：长边 800 像素的 JPEG，不带原文件的元数据，在单独的进程里解码。
    pub async fn thumbnail(
        &self,
        record: &FileRecord,
        langs: &Languages,
    ) -> Result<Vec<u8>, Failure> {
        self.scaled(record, Scale::Thumbnail, langs).await
    }

    /// 文本文件的开头（`wonton__view_file` 的文本分支）：最多读 [`MAX_TEXT_PREVIEW_BYTES`] 字节，按内容判断是不是文本——
    /// 能按 UTF-8 解、没有 NUL 字节才算，不只看 MIME；截断边界上剩下的半个多字节字符不算数。PDF 等其他二进制返回
    /// `not_viewable`，这类读不了内容。访问范围和 file_changed 由调用方的 `for_bot` 把过；读取名额和期限沿用缩略图那套。
    pub async fn text_preview(
        &self,
        record: &FileRecord,
        langs: &Languages,
    ) -> Result<TextHead, Failure> {
        let not_text = |why: String| Failure::new(FileFailure::NotViewable, why);
        let reading = self.thumbnail_slot(&record.origin, langs).await?;
        let read = tokio::time::timeout(
            self.thumbnail_read_timeout,
            self.read_head(record, reading, langs),
        )
        .await
        .map_err(|_| {
            thumbnail_read_timed_out(&record.origin, self.thumbnail_read_timeout, langs)
        })??;
        // 名额跟着读走，读完了就还；文本不用解码进程。
        drop(read.slot);
        if read.bytes.contains(&0) {
            return Err(not_text(l10n::text(
                langs,
                "files-not-text-nul",
                &[("name", record.name.as_str().into())],
            )));
        }
        // 先按整段判断是不是文本：只有截断边界上的半个字符不算数，中间解不开就是二进制。
        if let Err(error) = std::str::from_utf8(&read.bytes) {
            let tail = read.bytes.len() - error.valid_up_to();
            if !(read.truncated && tail < 4) {
                return Err(not_text(l10n::text(
                    langs,
                    "files-not-text-utf8",
                    &[("name", record.name.as_str().into())],
                )));
            }
        }
        // 内容最多上限字节；跨在边界上的那个多字节字符不完整，按替换字符算。
        let shown = &read.bytes[..read.bytes.len().min(MAX_TEXT_PREVIEW_BYTES)];
        let content = String::from_utf8_lossy(shown).into_owned();
        Ok(TextHead {
            content,
            total: read.total,
            read: shown.len(),
            truncated: read.truncated,
        })
    }

    /// PDF 的文字层（`wonton__view_file` 的 PDF 分支，ADR-0104）：整份读进内存（上限同缩略图），在图片助手里按页抽，
    /// 解析崩了报 `not_viewable`。名额和期限沿用缩略图那套，忙和超时报 `service_unavailable`。
    pub async fn pdf_text(
        &self,
        record: &FileRecord,
        langs: &Languages,
    ) -> Result<PdfText, Failure> {
        let data = self.view_input(record, langs).await?;
        let _decoding = self.decode_slot(langs)?;
        let extracted =
            tokio::time::timeout(self.thumbnail_decode_timeout, self.images.pdf_text(&data))
                .await
                .map_err(|_| view_busy(langs))?
                .map_err(pdf_failure)?;
        Ok(PdfText {
            text: extracted.text,
            pages_read: extracted.pages_read,
            pages_total: extracted.pages_total,
            truncated: extracted.truncated,
        })
    }

    /// 视频的时长和分辨率（`wonton__view_file` 的视频分支，ADR-0104）：和头像的检查不同，不要求正方、10 分钟内或 H.264。
    /// ISO-BMFF 的读取核心里本来就有，只在阻塞线程上跑。
    pub async fn video_info(
        &self,
        record: &FileRecord,
        langs: &Languages,
    ) -> Result<VideoMeta, Failure> {
        let data = self.view_input(record, langs).await?;
        let _decoding = self.decode_slot(langs)?;
        let parse = async {
            let langs = langs.clone();
            tokio::task::spawn_blocking(move || {
                crate::bot_media::probe_video(&data).map_err(|_| {
                    Failure::new(
                        FileFailure::NotViewable,
                        l10n::text(&langs, "files-video-unreadable", &[]),
                    )
                })
            })
            .await
            .map_err(|e| Failure::internal(format!("解析视频的任务中止：{e}")))?
        };
        let info = tokio::time::timeout(self.thumbnail_decode_timeout, parse)
            .await
            .map_err(|_| view_busy(langs))??;
        Ok(VideoMeta {
            width: info.width,
            height: info.height,
            duration_ms: info.duration_ms,
        })
    }

    /// 要看内容的整份读取：名额和期限同缩略图，超过上限报 `resource_too_large`。
    async fn view_input(&self, record: &FileRecord, langs: &Languages) -> Result<Vec<u8>, Failure> {
        let reading = self.thumbnail_slot(&record.origin, langs).await?;
        let (bytes, reading) = tokio::time::timeout(
            self.thumbnail_read_timeout,
            self.read_whole(record, reading, langs, too_big_for_parsing),
        )
        .await
        .map_err(|_| {
            thumbnail_read_timed_out(&record.origin, self.thumbnail_read_timeout, langs)
        })??;
        drop(reading);
        Ok(bytes)
    }

    /// 解析类工作的名额：满了如实报忙，不排着队等。
    fn decode_slot(&self, langs: &Languages) -> Result<tokio::sync::OwnedSemaphorePermit, Failure> {
        self.thumbnail_decodes
            .clone()
            .try_acquire_owned()
            .map_err(|_| view_busy(langs))
    }
}

/// 抽 PDF、读视频的名额满了或者到点了。
fn view_busy(langs: &Languages) -> Failure {
    Failure::new(
        FileFailure::ServiceUnavailable,
        l10n::text(langs, "files-view-busy", &[]),
    )
}

/// 抽 PDF 时图片助手那边的错误：内容的问题重试也一样（`not_viewable`），超时和起不来按 ADR-0104 的类别报。
fn pdf_failure(error: ImageError) -> Failure {
    match error {
        ImageError::Refused(why) => Failure::new(FileFailure::NotViewable, why),
        ImageError::TimedOut(why) => Failure::new(FileFailure::ServiceUnavailable, why),
        ImageError::Unavailable(why) => Failure::internal(why),
    }
}
