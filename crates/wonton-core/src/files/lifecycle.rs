use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::error::{Failure, OpenError};
use super::host::FileHost;
use super::limits::{PREVIEW_BUDGET, THUMBNAIL_READ_TIMEOUT};
use super::record::Registry;
use super::share_fs::{self, Shares};
use super::slots::{self, PluginSlots};
use super::thumbnails::{MAX_THUMBNAIL_DECODES, MAX_THUMBNAIL_READS, THUMBNAIL_DECODE_TIMEOUT};
use super::types::FilesConfig;
use super::uploads;
use crate::http::HttpClient;
use crate::mcp::audit::Audit;
use crate::plugin::hostdir::Owner;
use crate::plugin::image_worker::ImageWorker;

pub struct Files {
    pub(super) registry: Registry,
    pub(super) shares: Shares,
    pub(super) data_dir: PathBuf,
    // Home deletion excludes upload placement and recovery, which can publish new file records.
    pub(super) home_changes: std::sync::RwLock<()>,
    /// Bot 存文件的暂存目录（ADR-0027）。
    pub(super) saving_dir: PathBuf,
    pub(super) owner: Owner,
    pub(super) uploads: uploads::Uploads,
    pub(super) host: Arc<dyn FileHost>,
    pub(super) http: HttpClient,
    pub(super) audit: Arc<Audit>,
    pub(super) images: Arc<ImageWorker>,
    pub(super) local_thumbnail_reads: Arc<tokio::sync::Semaphore>,
    pub(super) plugin_thumbnail_reads: PluginSlots,
    pub(super) thumbnail_decodes: Arc<tokio::sync::Semaphore>,
    pub(super) thumbnail_read_timeout: Duration,
    pub(super) thumbnail_slot_wait: Duration,
    pub(super) thumbnail_decode_timeout: Duration,
    /// 一个工具结果的预览一共等多久。
    pub(crate) preview_budget: Duration,
    /// 测试用：拿着写锁时，读本地文件做缩略图的线程卡住，就像存储不回答。
    #[cfg(test)]
    pub(super) local_reads_stalled: Arc<tokio::sync::RwLock<()>>,
}

impl Files {
    /// Open the registry and recover interrupted deletions in existing private homes.
    pub fn open(
        config: &FilesConfig,
        host: Arc<dyn FileHost>,
        http: crate::http::HttpClient,
        audit: Arc<Audit>,
        images: Arc<ImageWorker>,
    ) -> Result<Self, OpenError> {
        for path in [&config.dir, &config.shares_dir] {
            fs::create_dir_all(path).map_err(|source| OpenError::Create {
                path: path.clone(),
                source,
            })?;
        }
        let registry = Registry::open(config.dir.join("records"))?;
        let saving_dir = config.dir.join("saving");
        share_fs::saving::reset_staging(&saving_dir).map_err(|source| OpenError::Create {
            path: saving_dir.clone(),
            source,
        })?;
        let shares = Shares::new(config.shares_dir.clone());
        Self::recover_homes(&config.data_dir).map_err(OpenError::Removal)?;
        Ok(Self {
            registry,
            shares,
            data_dir: config.data_dir.clone(),
            home_changes: std::sync::RwLock::default(),
            saving_dir,
            owner: config.owner,
            uploads: uploads::Uploads::open(&config.dir, config.owner)?,
            host,
            http,
            audit,
            images,
            local_thumbnail_reads: Arc::new(tokio::sync::Semaphore::new(MAX_THUMBNAIL_READS)),
            plugin_thumbnail_reads: PluginSlots::new(),
            thumbnail_decodes: Arc::new(tokio::sync::Semaphore::new(MAX_THUMBNAIL_DECODES)),
            thumbnail_read_timeout: THUMBNAIL_READ_TIMEOUT,
            thumbnail_slot_wait: slots::SLOT_WAIT,
            thumbnail_decode_timeout: THUMBNAIL_DECODE_TIMEOUT,
            preview_budget: PREVIEW_BUDGET,
            #[cfg(test)]
            local_reads_stalled: Arc::default(),
        })
    }

    /// 同步的文件操作放到阻塞线程上：`fsync` 可能很慢，不能占着 tokio 的工作线程。
    pub(super) async fn blocking<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Self) -> Result<T, Failure> + Send + 'static,
    ) -> Result<T, Failure> {
        let files = self.clone();
        tokio::task::spawn_blocking(move || work(&files))
            .await
            .map_err(|e| Failure::internal(format!("文件操作的任务中止：{e}")))?
    }
}
