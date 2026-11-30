use axum::body::Body;
use hyper::Method;
use wonton_protocol::{FileFailure, FileId, FileInfo};

use super::Files;
use super::content::{can_thumbnail, declared_type, served_type};
use super::error::{Failure, share_failure};
use super::limits::MAX_RESOURCE_BYTES;
use super::record::{Accessor, FileRecord, Origin};
use super::resource::{self, InternalUrl, RemoteRequest};
use super::share_fs::{Opened, ShareRef};
use super::thumbnails::thumbnail_input_limit;
use crate::l10n;
use crate::plugin::languages::Languages;

/// 一次下载的字节从哪来。
pub enum Content {
    File(Opened),
    /// 插件的内网地址的响应，只检查过状态码。
    Remote(hyper::Response<Body>),
    /// `resources/read` 读到的内容。
    Bytes(Vec<u8>),
    /// `HEAD` 不为问一下大小把整个资源读进内存：大小是插件声明的。
    Unread {
        size: u64,
    },
}

impl Files {
    /// 文件信息。大小看当前的文件：主人改了文档，卡片显示当前的大小。
    pub async fn info(
        &self,
        id: &FileId,
        who: &Accessor,
        langs: &Languages,
    ) -> Result<FileInfo, Failure> {
        let record = self.authorize(id, who, langs).await?;
        let size = match &record.origin {
            Origin::Share { reference } | Origin::Upload { reference, .. } => Some(
                self.open_origin(&record.origin, reference.clone(), langs)
                    .await?
                    .snapshot
                    .size,
            ),
            Origin::Plugin { plugin, .. } => {
                self.host.check_plugin(plugin)?;
                record.declared_size
            }
        };
        let declared = record.mime_type.as_deref();
        let has_thumbnail = can_thumbnail(&record.name, declared)
            && size.is_none_or(|size| size <= thumbnail_input_limit(&record.origin));
        let mime_type = served_type(&record.name, declared)
            .map(str::to_owned)
            .or_else(|| declared.and_then(declared_type).map(str::to_owned));
        Ok(FileInfo {
            id: record.id,
            name: record.name,
            mime_type,
            size,
            source: record.source,
            has_thumbnail,
        })
    }

    pub(super) async fn open_share(
        &self,
        reference: ShareRef,
        langs: &Languages,
    ) -> Result<Opened, Failure> {
        let shares = self.shares.clone();
        tokio::task::spawn_blocking(move || shares.open(&reference))
            .await
            .map_err(|e| Failure::internal(format!("打开文件的任务中止：{e}")))?
            .map_err(|e| share_failure(e, langs))
    }

    /// 取字节。`request` 是要转给插件内网地址的方法和 `Range`。
    pub async fn content(
        &self,
        record: &FileRecord,
        request: RemoteRequest,
        langs: &Languages,
    ) -> Result<Content, Failure> {
        match &record.origin {
            Origin::Share { reference } | Origin::Upload { reference, .. } => self
                .open_origin(&record.origin, reference.clone(), langs)
                .await
                .map(Content::File),
            Origin::Plugin {
                plugin,
                uri,
                internal_url,
            } => {
                self.host.check_plugin(plugin)?;
                match internal_url {
                    Some(url) => {
                        let url = InternalUrl::parse(url, langs)
                            .map_err(|e| Failure::new(FileFailure::PermissionDenied, e))?;
                        let upstream = self.host.service_upstream(plugin, &url).await?;
                        resource::fetch(&self.http, &upstream, &url, &request, langs)
                            .await
                            .map(Content::Remote)
                    }
                    None => {
                        self.host.check_mcp(plugin)?;
                        match record.declared_size {
                            Some(size) if size > MAX_RESOURCE_BYTES as u64 => Err(Failure::new(
                                FileFailure::ResourceTooLarge,
                                l10n::text(
                                    langs,
                                    "files-declared-size-over-limit",
                                    &[(
                                        "limit",
                                        wonton_l10n::Arg::from((MAX_RESOURCE_BYTES >> 20) as i64),
                                    )],
                                ),
                            )),
                            Some(size) if request.method == Method::HEAD => {
                                Ok(Content::Unread { size })
                            }
                            _ => self
                                .host
                                .read_resource(plugin, uri)
                                .await
                                .map(Content::Bytes),
                        }
                    }
                }
            }
        }
    }
}
