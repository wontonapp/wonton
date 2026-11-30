//! 会话事件：令牌换新，或服务器不再接受当前令牌。

use futures_util::{Stream, stream};
use matrix_sdk::SessionChange;
use tokio::sync::broadcast::error::RecvError;

use super::MatrixSession;

/// 会话事件，客户端核心据此持久化新令牌，或提示用户重新配对。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    /// 访问令牌已用刷新令牌换新。
    TokensRefreshed,
    /// 服务器不再接受当前令牌。`soft_logout` 为假表示设备已被删除，只能重新配对。
    TokenRejected {
        /// 是否软登出：设备还在，换一个令牌即可恢复。
        soft_logout: bool,
    },
}

impl MatrixSession {
    /// 会话事件流。只包含订阅之后发生的事件。
    pub fn session_events(&self) -> impl Stream<Item = SessionEvent> + use<> {
        stream::unfold(
            self.client.subscribe_to_session_changes(),
            |mut receiver| async move {
                loop {
                    match receiver.recv().await {
                        Ok(SessionChange::TokensRefreshed) => {
                            return Some((SessionEvent::TokensRefreshed, receiver));
                        }
                        Ok(SessionChange::UnknownToken(data)) => {
                            let event = SessionEvent::TokenRejected {
                                soft_logout: data.soft_logout,
                            };
                            return Some((event, receiver));
                        }
                        // SDK 的通道只保留最新一条：落后时跳过的是旧事件，最新的一条照样收到。
                        Err(RecvError::Lagged(_)) => continue,
                        Err(RecvError::Closed) => return None,
                    }
                }
            },
        )
    }
}
