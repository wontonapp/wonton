//! 设置首页的 ViewModel：只由连接、聊天和插件的 ViewModel 算出来，自己不存东西。

mod link;
mod view;

pub(crate) use link::SettingsLink;

#[cfg(test)]
mod settings_tests;
