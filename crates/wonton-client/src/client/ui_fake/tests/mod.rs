//! 假数据入口的单元测试：塞进去的 ViewModel 和操作不落到作用域、页面栈照真核心的规则开关、
//! 确认卡片回答后带上设备、我的应用详情、通话群的 widget 入口、旁聊发照片不死锁。
//!
//! 各行为分在同名子模块，共用的夹具留在 `common`。

mod apps;
mod attachments;
mod call;
mod common;
mod devices;
mod pages;
mod seeded;
mod side_chat;
