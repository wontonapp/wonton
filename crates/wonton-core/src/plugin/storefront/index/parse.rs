use serde::Deserialize;
use wonton_protocol::StoreUnreadable;

use super::super::super::languages::Languages;
use super::super::onboarding::OnboardingCatalog;
use super::error::IndexError;
use super::filter::check;
use super::types::{DocsSpec, FORMAT, Index, IndexEntry};

/// `index.json`。
#[derive(Debug, Clone, Deserialize)]
struct IndexFile {
    format: u32,
    /// 第三方索引自己写的名字。
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    plugins: Vec<IndexEntry>,
    /// 读不懂时只影响帮助文档，所以这里不按 [`DocsSpec`] 解析。
    #[serde(default)]
    docs: Option<serde_json::Value>,
    /// 读不懂时只影响引导，所以这里不按 [`OnboardingCatalog`] 解析。
    #[serde(default)]
    onboarding: Option<serde_json::Value>,
    #[serde(default)]
    registry_mirrors: Option<serde_json::Value>,
}

impl Index {
    pub fn parse(json: &[u8], langs: &Languages) -> Result<Self, IndexError> {
        let format = serde_json::from_slice::<serde_json::Value>(json)
            .map_err(|e| IndexError::Invalid(e.to_string()))?
            .get("format")
            .and_then(serde_json::Value::as_u64);
        match format {
            Some(f) if f != u64::from(FORMAT) => {
                return Err(IndexError::NewerFormat(
                    u32::try_from(f).unwrap_or(u32::MAX),
                ));
            }
            Some(_) => {}
            None => {
                let why = crate::l10n::text(langs, "plugin-settings-store-index-no-format", &[]);
                return Err(IndexError::Invalid(why));
            }
        }
        let file: IndexFile =
            serde_json::from_slice(json).map_err(|e| IndexError::Invalid(e.to_string()))?;
        debug_assert_eq!(file.format, FORMAT);
        let mut index = Self {
            name: file.name,
            ..Self::default()
        };
        match file.docs.map(serde_json::from_value::<DocsSpec>) {
            Some(Ok(docs)) => index.docs = Some(docs),
            Some(Err(e)) => {
                index.docs_problem = Some(crate::l10n::text(
                    langs,
                    "plugin-settings-store-index-docs-problem",
                    &[("error", e.to_string().into())],
                ))
            }
            None => {}
        }
        match file
            .onboarding
            .map(serde_json::from_value::<OnboardingCatalog>)
        {
            Some(Ok(onboarding)) => index.onboarding = Some(onboarding),
            Some(Err(e)) => {
                index.onboarding_problem = Some(crate::l10n::text(
                    langs,
                    "plugin-settings-store-index-onboarding-problem",
                    &[("error", e.to_string().into())],
                ))
            }
            None => {}
        }
        match file.registry_mirrors.map(|value| {
            // 索引在缓存刷新时解析，校验消息按默认语言（ADR-0043 的回退）。
            super::super::super::registry_mirror::mirrors::parse(
                value,
                &super::super::super::languages::Languages::default(),
            )
        }) {
            Some(Ok(mirrors)) => index.registry_mirrors = mirrors,
            Some(Err(e)) => {
                let reason = crate::l10n::text(
                    langs,
                    "plugin-settings-store-index-mirrors-problem",
                    &[("error", e.to_string().into())],
                );
                tracing::warn!(%reason);
                index.registry_mirrors_problem = Some(reason);
            }
            None => {}
        }
        for entry in file.plugins {
            let source = entry.source.clone();
            match check(entry, &index.plugins, langs) {
                Ok(listed) => index.plugins.push(listed),
                Err(reason) => {
                    tracing::warn!(%source, %reason, "索引里的一项用不了，跳过");
                    index.skipped.push(StoreUnreadable { source, reason });
                }
            }
        }
        Ok(index)
    }
}
