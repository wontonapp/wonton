//! 服务的 `configs` 引用。

use serde::Deserialize;

use super::Scalar;

/// 服务的 `configs`：短语法只写配置名，放到 `/<名字>`；长语法可以指定目标、属主和权限。
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum ConfigRef {
    Short(String),
    Long(LongConfigRef),
}

impl ConfigRef {
    pub fn long(&self) -> LongConfigRef {
        match self {
            Self::Short(source) => LongConfigRef {
                source: source.clone(),
                target: None,
                uid: None,
                gid: None,
                mode: None,
            },
            Self::Long(long) => long.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LongConfigRef {
    pub source: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub uid: Option<Scalar>,
    #[serde(default)]
    pub gid: Option<Scalar>,
    #[serde(default)]
    pub mode: Option<Scalar>,
}
