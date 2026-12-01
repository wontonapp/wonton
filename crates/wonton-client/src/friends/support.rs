//! 各操作共用的支撑：名单归属、API 客户端、失败写回、后台任务。

use std::future::Future;
use std::sync::atomic::Ordering;

use wonton_protocol::{FriendFailure, FriendProblem, FriendsState};

use super::FriendsLink;
use super::api;
use super::api::Failure;

impl FriendsLink {
    /// 名单在服务器上：有自家服务器，而且这台设备登录的是主人（核心名单只归主人）。
    pub(super) fn uses_server(&self) -> bool {
        self.home.core_url().is_some() && self.server_scope.load(Ordering::SeqCst)
    }

    pub(super) fn api(&self) -> Result<api::Api, Failure> {
        // 已知隧道不通就立刻失败，不等 30 秒超时。
        if let Some(reason) = self.home.tunnel_outage() {
            return Err(Failure::transport(reason));
        }
        let proxy = self
            .home
            .view()
            .proxy
            .ok_or_else(|| Failure::unauthorized("friends-not-connected"))?;
        let base = self
            .home
            .core_url()
            .ok_or_else(|| Failure::unauthorized("friends-not-connected"))?;
        let client = {
            let mut cached = self.client.lock().expect("friends client lock");
            match cached.as_ref() {
                Some((settings, client)) if *settings == proxy => client.clone(),
                _ => {
                    let client = api::proxied_client(&proxy)?;
                    *cached = Some((proxy.clone(), client.clone()));
                    client
                }
            }
        };
        Ok(api::Api::new(base, client, Vec::new()))
    }

    pub(super) fn fail(&self, error: wonton_matrix::Error) {
        self.view.send_modify(|view| {
            view.state = FriendsState::Failed {
                problem: Failure::from_matrix(error).problem,
            }
        });
    }

    pub(super) fn fail_api(&self, failure: Failure) {
        tracing::info!(reason = ?failure.problem.reason, message = %failure.message, "friends api failed");
        self.view.send_modify(|view| {
            view.state = FriendsState::Failed {
                problem: failure.problem,
            }
        });
    }

    pub(super) fn fail_fixed(&self, reason: FriendFailure) {
        self.view.send_modify(|view| {
            view.state = FriendsState::Failed {
                problem: FriendProblem {
                    reason,
                    http_status: None,
                    matrix_errcode: None,
                    retry_after_ms: None,
                },
            }
        });
    }

    pub(super) fn fail_text(&self, reason: FriendFailure, message: String) {
        tracing::info!(%message, "friends local store failed");
        self.fail_fixed(reason);
    }

    pub(super) fn spawn(&self, task: impl Future<Output = ()> + Send + 'static) {
        self.handle.spawn(task);
    }
}
