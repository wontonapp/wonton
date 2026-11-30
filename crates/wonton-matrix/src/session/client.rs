//! 建 Matrix 客户端：加密、话题、代理、存储和跨进程锁。

use matrix_sdk::{
    Client, ClientBuildError, ClientBuilder, ThreadingSupport,
    cross_process_lock::CrossProcessLockConfig,
    encryption::{BackupDownloadStrategy, EncryptionSettings},
    sliding_sync::VersionBuilder,
};

use super::{SessionConfig, StoreConfig};
use crate::{
    Error, Result,
    store_holder::{StoreLease, holder_for},
};

pub(super) async fn build_client(
    config: &SessionConfig,
    versions: VersionBuilder,
) -> Result<(Client, Option<StoreLease>)> {
    crate::platform_tls::check_url(&config.homeserver_url).map_err(Error::Transport)?;
    let (builder, lease) = client_builder(&config.store, config.proxy.as_deref(), true);
    let client = builder
        .homeserver_url(&config.homeserver_url)
        .sliding_sync_version_builder(versions)
        .build()
        .await
        .map_err(client_build_error)?;
    Ok((client, lease))
}

/// 除了服务器地址以外的客户端设置，登录（[`crate::login`]）和会话共用。`cross_signing` 为假时登录后不自动建交叉签名：
/// 用现成账号登录时由之后恢复的会话来建，登录用的客户端用完就停，不在半路上传一半。
///
pub(crate) fn client_builder(
    store: &StoreConfig,
    proxy: Option<&str>,
    cross_signing: bool,
) -> (ClientBuilder, Option<StoreLease>) {
    let mut builder = Client::builder()
        .handle_refresh_tokens()
        // 事件缓存按话题分开记、主对话的未读不算话题回复，话题的未读按话题回执另算（ADR-0093 §4）。
        // 不订阅话题（MSC4306），所有话题都照常同步。
        .with_threading_support(ThreadingSupport::Enabled {
            with_subscriptions: false,
        })
        .with_encryption_settings(EncryptionSettings {
            // 登录后自动建交叉签名身份（账号还没有时）；服务器要支持 MSC3967，首次上传不要求再次认证。
            auto_enable_cross_signing: cross_signing,
            // 解密失败时再去密钥备份里找密钥，和 Element X 一样。
            backup_download_strategy: BackupDownloadStrategy::AfterDecryptionFailure,
            // 密钥备份随恢复一起建（[`MatrixSession::enable_recovery`]），不在登录时自动建。
            auto_enable_backups: false,
        });
    if let Some(proxy) = proxy {
        builder = builder.proxy(proxy);
    }
    // 持有者名和它的租约只在 SQLite 存储上要：只放内存的存储不和别人共用，名字无所谓。
    let (holder, lease) = match store {
        StoreConfig::InMemory => (None, None),
        StoreConfig::Sqlite { path, .. } => {
            let (holder, lease) = holder_for(Some(path.as_path()));
            (Some(holder), lease)
        }
    };
    if let Some(holder) = holder {
        builder = builder.cross_process_store_config(CrossProcessLockConfig::multi_process(holder));
    }
    if let StoreConfig::Sqlite { path, passphrase } = store {
        builder = builder.sqlite_store(path, passphrase.as_deref());
    }
    (builder, lease)
}

fn client_build_error(error: ClientBuildError) -> Error {
    match error {
        ClientBuildError::Http(http) => (&http).into(),
        ClientBuildError::Url(source) => Error::InvalidInput(format!("服务器地址无效：{source}")),
        ClientBuildError::SlidingSyncVersion(source) => Error::NotReady(format!(
            "服务器不支持 Simplified Sliding Sync（MSC4186）：{source}"
        )),
        other => Error::Upstream(other.to_string()),
    }
}
