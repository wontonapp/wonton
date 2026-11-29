use serde::{Deserialize, Serialize};

/// 发起升级的请求体。镜像仓库由家里服务器的配置决定，请求指定不了别的镜像。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreUpgradeRequest {
    /// 主人确认的 [`CoreUpgradeOffer::digest`]。
    pub digest: String,
}

/// 查新版本的请求体。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreUpgradeCheckRequest {
    /// 主人点了“检查”：下载时按镜像大小加余量看磁盘。否则是打开升级页顺带查，磁盘剩不到 5 GB 就不下载（ADR-0025）。
    pub manual: bool,
}
