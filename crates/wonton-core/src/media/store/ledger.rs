//! 配额账的两本账：向提供方上传、设备上的离线文件。

use super::DEFAULT_PROVIDER_UPLOAD_LIMIT;
use super::MediaStoreError;

/// 两本配额账：向提供方上传、设备上的离线文件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ledger {
    ProviderUpload,
    DeviceOffline,
}

impl Ledger {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::ProviderUpload => "provider_upload",
            Self::DeviceOffline => "device_offline",
        }
    }

    /// 一本账按什么分行：上传按提供方，离线按设备；另一维存空串。
    pub(super) fn keys<'a>(
        self,
        provider: Option<&'a str>,
        device: Option<&'a str>,
    ) -> Result<(&'a str, &'a str), MediaStoreError> {
        match self {
            Self::ProviderUpload => Ok((provider.ok_or(MediaStoreError::MissingProvider)?, "")),
            Self::DeviceOffline => Ok(("", device.ok_or(MediaStoreError::MissingDevice)?)),
        }
    }

    pub(super) fn default_limit(self) -> Option<u64> {
        match self {
            Self::ProviderUpload => Some(DEFAULT_PROVIDER_UPLOAD_LIMIT),
            Self::DeviceOffline => None,
        }
    }

    /// 已用 `used` 再记 `bytes` 之后的用量；超上限回 [`MediaStoreError::QuotaExceeded`]。
    pub(super) fn after(
        self,
        used: u64,
        limit: Option<u64>,
        bytes: u64,
    ) -> Result<u64, MediaStoreError> {
        let total = used
            .checked_add(bytes)
            .ok_or(MediaStoreError::QuotaOverflow { used, want: bytes })?;
        match limit {
            Some(limit) if total > limit => Err(MediaStoreError::QuotaExceeded {
                ledger: self.as_str(),
                used,
                limit,
                want: bytes,
            }),
            _ => Ok(total),
        }
    }
}
