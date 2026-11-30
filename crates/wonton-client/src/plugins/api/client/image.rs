//! 插件图片：只取核心图片接口下面的地址。

use super::*;

const IMAGE_PREFIX: &str = "/_wonton/api/images/";

impl CoreApi {
    /// `PluginImage.path` 是核心给的地址，只取图片接口下面的。
    pub(crate) async fn image(&self, image: &PluginImage) -> Result<Vec<u8>, PluginProblem> {
        if !image.path.starts_with(IMAGE_PREFIX) {
            return Err(PluginProblem {
                reason: PluginFailure::Invalid,
                min_version: None,
                message: l10n!(
                    CATALOG,
                    language(),
                    "plugins-api-not-image-url",
                    reason = image.path.as_str()
                ),
                settings: None,
            });
        }
        let url = self.base.join(&image.path).map_err(|e| PluginProblem {
            reason: PluginFailure::Invalid,
            min_version: None,
            message: l10n!(
                CATALOG,
                language(),
                "plugins-api-not-image-url",
                reason = e.to_string()
            ),
            settings: None,
        })?;
        // 上面看的是规范化之前的写法，`images/../devices` 也能通过。
        if !url.path().starts_with(IMAGE_PREFIX) {
            return Err(PluginProblem {
                reason: PluginFailure::Invalid,
                min_version: None,
                message: l10n!(
                    CATALOG,
                    language(),
                    "plugins-api-not-image-url",
                    reason = image.path.as_str()
                ),
                settings: None,
            });
        }
        self.send(Method::GET, url, None, READ_TIMEOUT).await
    }
}
