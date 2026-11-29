use serde::{Deserialize, Serialize};

/// 核心的一个版本。digest 是版本的身份（ADR-0012），版本号只给人看。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreVersion {
    /// 镜像的 `org.opencontainers.image.version` 标签，如 `0.3.0`。开发版的镜像没有。
    pub version: Option<String>,
    /// `sha256:…`。本机构建、没推过仓库的镜像没有。
    pub digest: Option<String>,
}

/// 升级的目标。发起升级必须带 digest，所以这里总有：判断“已完成”靠它和正在运行的 digest 比，两边都空不能算相等。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CoreUpgradeTarget {
    pub digest: String,
    pub version: Option<String>,
}
