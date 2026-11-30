//! 消息文字里的链接：认出来、补全协议，按核心的判断给类别（ADR-0065 第 3 节）。壳只按类别打开。
//!
//! 认这些东西：http(s) 网址、不带协议的域名、邮箱、`mailto:`、电话（`tel:` 和带 `+` 的 E.164 号码）、
//! 云吞自己的 `wonton://`。认不出的就不是链接，不猜。
//!
//! 门面：对外只留类型和入口，按职责分在下面的模块里——按地址分类、matrix.to 永久链接、文字里的号码、
//! 链接预览用的第一个外部链接。

mod external;
mod matrix;
mod phones;
mod targets;
#[cfg(test)]
mod tests;

use url::Url;

pub(crate) use external::first_external_link;
pub(crate) use matrix::matrix_target;
pub(crate) use phones::phones;

/// 认链接要用到的这台服务器的事实：只有已装插件的网页地址。别的都从地址本身看。
#[derive(Default)]
pub(crate) struct LinkTargets {
    /// 插件的网页地址和插件 ID：来源和路径都对得上才是这个插件的页面。
    plugins: Vec<(String, Url)>,
}

/// 文字里第一个外部 http(s) 链接，链接预览用它（ADR-0065）：`raw` 是原文里找到的那段（发事件时写进
/// `matched_url`），`url` 是补全协议后的地址（取预览用它）。插件页和 matrix.to 不是外部链接。
pub(crate) struct ExternalLink {
    pub(crate) raw: String,
    pub(crate) url: String,
}

/// 测试里直接给出插件表，不用造整个 `PluginsViewModel`。
#[cfg(test)]
pub(crate) fn test_targets(pairs: &[(&str, &str)]) -> LinkTargets {
    LinkTargets {
        plugins: pairs
            .iter()
            .map(|(id, url)| ((*id).to_owned(), Url::parse(url).unwrap()))
            .collect(),
    }
}
