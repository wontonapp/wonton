use serde::{Deserialize, Serialize};

/// 核心处理过的一张图片：图标是 PNG，截图是 JPEG。用 `ClientCore::load_plugin_image` 取。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PluginImage {
    /// 核心上的地址（以 `/_wonton/api/images/` 开头）。同一个地址的内容不变，可以当缓存的键。
    pub path: String,
}

/// 插件的图标：正方形、满幅，壳裁成圆角方形显示。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct PluginIcon {
    /// 192×192，列表和主屏用。
    pub small: PluginImage,
    /// 512×512，详情页和确认页用。
    pub large: PluginImage,
}
