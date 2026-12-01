//! 好友登记表的行为：用户名与身份的保留、接受、移除、订阅通知、落盘与打开时间。

mod acceptance;
mod access_time;
pub(super) mod common;
mod identity;
mod persistence;
mod watch;
