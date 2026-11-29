//! 流程的驱动循环：命令、对方请求、SDK 状态变化和几个计时器都在一个 `select!` 里等。

use std::pin::Pin;
use std::sync::{Arc, Weak};

use futures_util::{Stream, StreamExt};
use tokio::sync::mpsc;
use wonton_matrix::{Error, MatrixSession, SelfVerification};
use wonton_protocol::VerificationFlow;

use super::super::ChatLink;
use super::super::handoff;
use super::commands::{accept, apply_command};
use super::incoming::receive;
use super::keys::{ask_again, finish_keys, key_deadline, keys_ready, sleep_until};
use super::session::current_link;
use super::snapshot::{fail, report, update};
use super::state::{Command, Flow};

pub(super) async fn run(
    chat: Weak<ChatLink>,
    session: Arc<MatrixSession>,
    mut commands: mpsc::UnboundedReceiver<Command>,
    mut incoming: Pin<Box<dyn Stream<Item = wonton_matrix::Result<SelfVerification>> + Send>>,
) {
    let mut flow: Option<Flow> = None;
    let mut encryption = Box::pin(session.encryption_states());
    loop {
        let deadline = flow.as_ref().and_then(|flow| flow.keys_deadline);
        // 期限过了还在等迟到的秘密时也算“在等”，秘密一齐就当场收尾，不用等下一次状态变化。
        let waiting = deadline.is_some() || flow.as_ref().is_some_and(|flow| flow.late);
        let keys_ready = waiting && keys_ready(&session);
        let ask = flow
            .as_ref()
            .and_then(|flow| flow.next_ask)
            .filter(|_| !keys_ready);
        let answer_by = flow.as_ref().and_then(|flow| flow.answer_by);
        tokio::select! {
            command = commands.recv() => {
                let Some(command) = command else { return };
                let Some(link) = current_link(&chat, &session) else { return };
                apply_command(&link, &session, &mut flow, command).await;
            }
            request = incoming.next() => {
                let Some(request) = request else { return };
                let Some(link) = current_link(&chat, &session) else { return };
                match request {
                    Ok(request) => {
                        receive(&link, &mut flow, request);
                        if let Some(flow_id) = handoff::should_accept(&link, &session) {
                            accept(&link, &session, &mut flow, flow_id).await;
                        }
                    }
                    // 这是别的请求对象上的处理错误，与当前流程无关，不能把它取消掉。
                    Err(error) => report(&link, &error),
                }
            }
            change = next_change(&mut flow) => {
                let Some(link) = current_link(&chat, &session) else { return };
                match change {
                    Some(Ok(snapshot)) => update(&link, &mut flow, snapshot),
                    Some(Err(error)) => fail(&link, &mut flow, &error),
                    None => fail(&link, &mut flow, &Error::Upstream(
                        "Device verification stream ended before completion".into(),
                    )),
                }
            }
            state = encryption.next() => {
                if state.is_none() { return; }
                let Some(link) = current_link(&chat, &session) else { return };
                finish_keys(&link, &session, &mut flow, false);
            }
            () = key_deadline(deadline, keys_ready) => {
                let Some(link) = current_link(&chat, &session) else { return };
                finish_keys(&link, &session, &mut flow, !keys_ready);
            }
            () = sleep_until(ask) => ask_again(&session, &mut flow).await,
            () = sleep_until(answer_by) => {
                if let Some(flow) = flow.as_mut() {
                    flow.answer_by = None;
                }
                let Some(link) = current_link(&chat, &session) else { return };
                handoff::no_answer(&link);
            }
        }
    }
}

async fn next_change(flow: &mut Option<Flow>) -> Option<wonton_matrix::Result<VerificationFlow>> {
    match flow {
        Some(flow) if !flow.finished && flow.keys_deadline.is_none() => flow.changes.next().await,
        _ => std::future::pending().await,
    }
}
