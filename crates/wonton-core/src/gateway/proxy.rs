//! 反向代理：把已鉴权的请求转发给插件或身份提供方，支持 WebSocket 等协议升级。

mod cancel;
mod error;
mod forward;
mod headers;
mod target;
#[cfg(test)]
mod tests;
mod transport;

pub(crate) use cancel::Cancel;
pub use error::ForwardError;
pub use forward::{forward, forward_or};
pub(crate) use headers::add_document_isolation_policy;
pub use target::{Forwarded, Target};
