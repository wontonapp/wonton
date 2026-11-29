//! 手机上有文件时的卡片，以及和服务器核对手机这份新不新。

use std::time::{Duration, Instant};

use wonton_protocol::{FileCard, FileId, FileInfo, FileSource};

use super::FilesLink;
use super::api::Api;
use super::download;
use super::util::lock;

/// 文件卡片缓存多久。来源和大小几乎不变，滚动时间线不用每次问。失败的不缓存。
pub(super) const CARD_TTL: Duration = Duration::from_secs(60);

impl FilesLink {
    /// 手机上有完整文件时给一张不依赖连接的卡片：名字和大小在下载记录里，类型问不到就空着，卡片按扩展名给按钮。
    /// 记录清掉了（只清记录）文件也还在：下载目录里这个编号就一个文件。
    pub(super) fn local_card(&self, id: &FileId) -> Option<FileCard> {
        match self.store.finished_download(id) {
            Some(record) => {
                let path = self
                    .downloads_dir
                    .join(download::relative_path(id, &record.name));
                path.is_file().then(|| FileCard::Ready {
                    info: FileInfo {
                        id: id.clone(),
                        name: record.name,
                        mime_type: None,
                        size: record.total_bytes,
                        source: record.source.unwrap_or(FileSource::Unknown),
                        has_thumbnail: false,
                    },
                })
            }
            None => {
                let mut files = std::fs::read_dir(self.downloads_dir.join(id.as_str()))
                    .ok()?
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| entry.file_type().ok().is_some_and(|kind| kind.is_file()))
                    .collect::<Vec<_>>();
                files.sort_by_key(|entry| entry.file_name());
                let file = files.first()?;
                let name = file.file_name().to_string_lossy().into_owned();
                let size = file.metadata().ok().map(|meta| meta.len());
                Some(FileCard::Ready {
                    info: FileInfo {
                        id: id.clone(),
                        name,
                        mime_type: None,
                        size,
                        source: FileSource::Unknown,
                        has_thumbnail: false,
                    },
                })
            }
        }
    }

    /// 服务器上的文件改过后手机上这份就是旧的：记下来，卡片不再让直接打开，给重新下载。
    /// 只核对做完的下载：半截文件接着下时 `If-Range` 对不上会从头来，不用管。连不上就不妄说。
    pub(super) async fn check_local_copy(&self, id: &FileId) {
        let Some(record) = self.store.finished_download(id) else {
            return;
        };
        let due = match lock(&self.checked).get(id) {
            Some(at) => at.elapsed() >= CARD_TTL,
            None => true,
        };
        if !due {
            return;
        }
        let path = self
            .downloads_dir
            .join(download::relative_path(id, &record.name));
        let (Some(saved), true) = (record.etag(), path.is_file()) else {
            // 没有 ETag 就对不上，文件不在了也没得核对：不妄说旧的。
            return;
        };
        lock(&self.checked).insert(id.clone(), Instant::now());
        let Ok(api) = Api::connect(&self.home) else {
            return;
        };
        let Some(etag) = api.content_etag(id).await else {
            // 核心没答上来：不妄说。
            return;
        };
        if etag == saved {
            lock(&self.stale).remove(id);
        } else {
            tracing::info!(file = %id, "the file at home has changed since it was downloaded");
            lock(&self.stale).insert(id.clone());
        }
    }
}
