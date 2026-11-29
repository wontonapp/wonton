//! 页面网址：https 判定、插件站内的路径和拼接。

use url::Url;
use wonton_protocol::{CoreError, InstalledPlugin, TabRef};

use super::super::invalid;
use crate::l10n::{CATALOG, language};
use wonton_l10n::l10n;

/// 公网网页只收 `https://`（ADR-0052）：明文网页和插件页并排出现，容易被当成自家页面。
pub(crate) fn is_https_url(url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some())
}

/// 插件里的路径必须落在插件自己的网站上，落在外面就按公网网页、别的插件的页算，不是这个插件的。
pub(crate) fn checked_plugin_path(
    tab: &TabRef,
    plugin: &InstalledPlugin,
) -> Result<TabRef, CoreError> {
    let TabRef::PluginPath { path, .. } = tab else {
        return Ok(tab.clone());
    };
    if page_url(plugin.web_url.as_deref(), Some(path)).is_some() {
        return Ok(tab.clone());
    }
    Err(invalid(&l10n!(
        CATALOG,
        language(),
        "panel-pin-path-outside"
    )))
}

/// 插件网页入口下的网址。路径只留在插件网站内：以 `/` 开头的路径直接接在来源后面，
/// 不能交给 `Url::join`，否则 `//evil.example/x` 会被当成协议相对网址跳到别的主机（ADR-0052）。
pub(crate) fn page_url(base: Option<&str>, page: Option<&str>) -> Option<String> {
    let base = Url::parse(base?).ok()?;
    let Some(path) = page else {
        return Some(base.to_string());
    };
    let url = if path.starts_with('/') {
        Url::parse(&format!("{}{path}", base.origin().ascii_serialization())).ok()?
    } else {
        base.join(path).ok()?
    };
    (url.origin() == base.origin()).then(|| url.to_string())
}
