//! 有没有别的设备可以验证：跟着自己的设备列表和加密状态刷新“能不能用另一台设备确认”。

use std::sync::{Arc, Weak};

use futures_util::StreamExt;
use wonton_matrix::{MatrixSession, Verification};

use super::super::ChatLink;
use super::super::recovery;
use super::session::current_link;
use super::snapshot::report;

pub(super) async fn watch_availability(chat: Weak<ChatLink>, session: Arc<MatrixSession>) {
    let changes = match session.own_devices_changed().await {
        Ok(changes) => changes,
        Err(error) => {
            if let Some(link) = current_link(&chat, &session) {
                report(&link, &error);
            }
            return;
        }
    };
    let mut changes = std::pin::pin!(changes);
    let mut states = std::pin::pin!(session.encryption_states());
    loop {
        let available = if session.encryption_state().verification == Verification::Unverified {
            session.has_devices_to_verify_against().await
        } else {
            Ok(false)
        };
        let Some(link) = current_link(&chat, &session) else {
            return;
        };
        match available {
            Ok(available) => {
                link.view.send_modify(|view| {
                    view.encryption.can_verify_with_other_device = available
                        && session.encryption_state().verification == Verification::Unverified;
                    recovery::refresh(&mut view.encryption);
                });
            }
            Err(error) => {
                link.view.send_modify(|view| {
                    view.encryption.can_verify_with_other_device = false;
                    recovery::refresh(&mut view.encryption);
                });
                report(&link, &error);
            }
        }
        drop(link);
        tokio::select! {
            change = changes.next() => if change.is_none() { return; },
            state = states.next() => if state.is_none() { return; },
        }
    }
}
