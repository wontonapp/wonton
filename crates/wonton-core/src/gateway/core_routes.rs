//! 核心域名 `<base>` 上的路由。改状态的请求只接受同源（`isolation::write_allowed`）。

mod bot_pages;
mod chains;
mod confirmations;
mod friends;
mod link_preview;
mod me;
mod members;
mod peers;
mod plugins;
mod roles;
mod session;
mod sharing;
mod table;

pub use table::routes;
