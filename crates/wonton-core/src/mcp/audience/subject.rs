/// 卡片问的是哪类事，决定发给谁（ADR-0045 的权限表）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Subject {
    /// 调插件的工具、Agent 自己的工具：发给 Bot 的归属人。
    Tool,
    /// 会删、会覆盖的工具调用，在“删除要管理员批”的封顶下：发给所有管理员（ADR-0088 第 5 节）。
    ToolDelete,
    /// 装卸、升级插件，开关插件的权限：按归属人的 install_apps 决定。
    PluginAdmin,
}
