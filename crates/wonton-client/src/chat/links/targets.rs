use std::net::IpAddr;

use linkify::LinkKind;
use url::Url;
use wonton_protocol::{PluginsViewModel, RichLink, RichLinkKind};

use super::LinkTargets;
use super::matrix::matrix_target;
use super::phones::{canonical_phone, digits};

impl LinkTargets {
    pub(crate) fn of(plugins: &PluginsViewModel) -> Self {
        let installed = plugins
            .installed
            .as_ref()
            .map(|installed| installed.plugins.as_slice())
            .unwrap_or_default();
        Self {
            plugins: installed
                .iter()
                .filter_map(|plugin| {
                    let base = Url::parse(plugin.web_url.as_deref()?).ok()?;
                    Some((plugin.id.clone(), base))
                })
                .collect(),
        }
    }

    /// 一段文字是不是链接，是的话是什么链接。`found` 已经去掉了句尾的中文标点。
    pub(crate) fn link(&self, found: &str, kind: &LinkKind) -> Option<RichLink> {
        if found.starts_with('+')
            && let Some(link) = self.tel(found, 8)
        {
            return Some(link);
        }
        if let Ok(url) = Url::parse(found) {
            match url.scheme() {
                "http" | "https" => return self.web(url),
                "mailto" => return self.mail(url.path()),
                "tel" => return self.tel(url.path(), 3),
                "wonton" => {
                    return Some(RichLink {
                        url: url.to_string(),
                        kind: RichLinkKind::Other,
                    });
                }
                // `example.com:8080` 会解析成 scheme 是 `example.com`，按不带协议的地址再试一次。
                _ => {}
            }
        }
        if *kind == LinkKind::Email {
            return self.mail(found);
        }
        self.schemeless(found)
    }

    /// Markdown 里显式写出来的目标。相对路径（`main.rs`、`docs/a.md`）不补协议，显示成普通文字；带协议的照常分类。
    pub(crate) fn explicit(&self, found: &str) -> Option<RichLink> {
        let url = Url::parse(found).ok()?;
        let kind = match url.scheme() {
            "http" | "https" => return self.web(url),
            "mailto" => return self.mail(url.path()),
            "tel" => return self.tel(url.path(), 3),
            "wonton" => RichLinkKind::Other,
            _ => return None,
        };
        Some(RichLink {
            url: url.to_string(),
            kind,
        })
    }

    /// 不带协议的地址：顶级域要在公共后缀表里，并躲开和文件扩展名撞名的那些。
    fn schemeless(&self, text: &str) -> Option<RichLink> {
        let url = Url::parse(&format!("http://{text}")).ok()?;
        let host = url.host_str()?;
        if host.parse::<IpAddr>().is_ok() {
            return self.web(url);
        }
        let tld = host.rsplit_once('.')?.1.to_ascii_lowercase();
        // 公共后缀表对不认识的顶级域也回一个后缀，只有表里的顶级域才带类型。
        let known = SPECIAL_USE_TLDS.contains(&tld.as_str())
            || psl::suffix(tld.as_bytes()).is_some_and(|suffix| {
                suffix.typ().is_some() && suffix.as_bytes() == tld.as_bytes()
            });
        if !known {
            return None;
        }
        // 没有别的线索（路径、端口、`www.`）时，和常见文件扩展名撞名的顶级域按文件名算：Agent 天天说
        // `main.rs`、`config.yaml`。代价是单独一个 `example.app` 要点成链接得加上路径或 `www.`。
        let bare = url.path() == "/"
            && url.port().is_none()
            && !host.to_ascii_lowercase().starts_with("www.");
        if bare && FILE_EXTENSIONS.contains(&tld.as_str()) {
            return None;
        }
        self.web(url)
    }

    fn web(&self, url: Url) -> Option<RichLink> {
        url.host_str()?;
        let kind = match matrix_target(&url) {
            Some(target) => RichLinkKind::Matrix { target },
            None => self.plugin(&url),
        };
        Some(RichLink {
            url: url.to_string(),
            kind,
        })
    }

    /// 没有 scheme 的邮箱。
    fn mail(&self, address: &str) -> Option<RichLink> {
        Url::parse(&format!("mailto:{address}")).ok()?;
        Some(RichLink {
            url: format!("mailto:{address}"),
            kind: RichLinkKind::Email,
        })
    }

    /// 号码。正文里裸写的按 E.164 至少 8 位收；`tel:` 明写出来的（`fewest` 是 3）连内部短号也认。
    fn tel(&self, text: &str, fewest: usize) -> Option<RichLink> {
        let number = canonical_phone(text)?;
        (fewest..=15)
            .contains(&digits(&number))
            .then_some(RichLink {
                url: format!("tel:{number}"),
                kind: RichLinkKind::Phone,
            })
    }

    fn plugin(&self, url: &Url) -> RichLinkKind {
        let origin = url.origin();
        self.plugins
            .iter()
            .find(|(_, base)| base.origin() == origin && url.path().starts_with(base.path()))
            .map_or(RichLinkKind::External, |(plugin_id, _)| {
                RichLinkKind::Plugin {
                    plugin_id: plugin_id.clone(),
                }
            })
    }
}

/// 公共后缀表之外、家里服务器自己用的顶级域：`localhost` 的插件地址和 `internal` 的别名。
const SPECIAL_USE_TLDS: [&str; 4] = ["internal", "local", "localhost", "test"];

/// 和文件扩展名撞名的顶级域：只有地址里没有路径、端口和 `www.` 前缀时才算文件名。消息里的文件名比这些域名常见。
const FILE_EXTENSIONS: [&str; 25] = [
    "app", "css", "csv", "gif", "gz", "html", "jpeg", "jpg", "js", "json", "log", "md", "mov",
    "mp3", "mp4", "pdf", "pl", "png", "py", "rs", "sh", "svg", "toml", "yaml", "yml",
];
