use serde::{Deserialize, Serialize};

/// 插件页在问摄像头和麦克风。发请求的必须是这个页面自己的源，页面里嵌的其他源（如第三方 iframe）直接拒，
/// 不出这张询问。要不要摄像头、要不要麦克风分开给，壳按它写询问的文字。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TabMediaPrompt {
    pub plugin_id: String,
    /// 插件的显示名；装着列表里没有时是插件 ID。
    pub plugin_title: String,
    pub camera: bool,
    pub microphone: bool,
}
