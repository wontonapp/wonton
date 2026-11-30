//! MCP Apps 的 HTTP 入口：宿主页、工具调用、资源读取和发消息。
//!
//! 宿主按 Bot 钉页的 ID 取界面（ADR-0052，钉页已去掉）；收件箱（ADR-0119）接手后改成按它自己存的页面取，
//! 届时删掉按钉页 ID 取页的路径和 `plugin::pins`。
//!
//! 宿主页由核心给，App 的 WebView 直接加载；界面放在它里面带 `sandbox` 的 iframe 里，只能经
//! postMessage 和宿主页说 MCP Apps 的话。工具调用只限提供这个界面的插件声明给界面用的工具，
//! 经总线转发，敏感的照常请主人确认。

use super::{Gateway, TunnelPeer};

mod calls;
mod guard;
mod host_api;
mod message_api;
mod page;
mod pin;
mod policy;
mod read_api;
mod resource;
#[cfg(test)]
mod tests;
mod tools_api;

pub(crate) use calls::AppCalls;
pub(super) use calls::{call, result};
pub(super) use guard::{failed, unauthorized};
pub(super) use host_api::host;
pub(super) use message_api::message;
#[cfg(test)]
pub(super) use page::HOST_PAGE;
pub(super) use page::error_page;
pub(super) use page::host_page;
pub(super) use pin::{PinRef, find_pin, resource_pin};
pub(super) use policy::{frame_policy, host_policy};
pub(super) use read_api::read;
#[cfg(test)]
pub(super) use resource::MAX_RESOURCE;
pub(super) use resource::{html, resource_csp};
pub(super) use tools_api::tools;
