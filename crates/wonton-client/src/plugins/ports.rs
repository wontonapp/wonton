//! 页面告诉核心哪些插件正在显示：后台暂停自动端口映射。

use std::collections::HashSet;

use wonton_protocol::CoreError;

use super::PluginsLink;

impl PluginsLink {
    /// `SetPortMapping`：开关先存下，绑定的结果在 `port_mappings` 里。
    pub(crate) fn set_port_mapping(
        &self,
        plugin_id: String,
        enabled: bool,
    ) -> Result<(), CoreError> {
        self.ports.set_enabled(plugin_id, enabled)
    }

    /// 主页面栈和内容窗口正在显示的插件；后台暂停自动映射，手动开关不受影响。
    pub(crate) fn set_visible_plugins(&self, plugins: HashSet<String>) {
        self.ports.set_visible(plugins);
    }
}
