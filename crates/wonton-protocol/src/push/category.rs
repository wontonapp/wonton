use super::NotificationCategory;

impl NotificationCategory {
    /// 按通知设置页里的显示顺序。
    pub const ALL: [Self; 3] = [Self::Message, Self::Confirmation, Self::PluginNotice];
}
