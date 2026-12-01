//! 删配对：主人移除、名单撤回，以及对方删了我们的通知。

use std::sync::Arc;

use iroh::EndpointId;
use wonton_tunnel::peer_pair::notify_removed;

use super::super::{PeerRequest, PeerStoreError, Peers, Phase};

impl Peers {
    /// 主人移除一台服务器：记录删掉、名单撤掉，自己发出的请求一并取消，通知对方（尽力而为，不挡着返回）。
    /// 对方删了我们时，那边已经没有记录，收到通知也只当没这回事，不算错。
    pub async fn remove(self: &Arc<Self>, server_name: &str) -> Result<bool, PeerStoreError> {
        let (record, cancelled) = {
            let mut inner = self.lock();
            let record = inner.peers.remove(server_name);
            let cancelled: Vec<PeerRequest> = {
                let (matching, rest): (Vec<_>, Vec<_>) = inner
                    .requests
                    .drain(..)
                    .partition(|request| request.server_name == server_name);
                inner.requests = rest;
                matching
            };
            if record.is_none() && cancelled.is_empty() {
                return Ok(false);
            }
            self.save(&inner)?;
            if let Some(record) = &record {
                self.retract(server_name, record.endpoint_id);
            }
            (record, cancelled)
        };
        tracing::info!(server = %server_name, "移除了和对方服务器的配对");
        // 对方删了我们、这边只是把记录清掉时，它的记录已经没了：通知照样发，送到也只当没这回事。
        let own = self.own.server_name.clone();
        let mut targets = Vec::new();
        match record {
            Some(record) if record.phase != Phase::RemovedByPeer => {
                targets.push(record.endpoint_addr())
            }
            Some(_) => {}
            None => {}
        }
        for request in cancelled {
            targets.push(request.endpoint_addr());
        }
        for addr in targets {
            let endpoint = self.tunnel.endpoint.clone();
            let own = own.clone();
            tokio::spawn(async move {
                // 一次就够：对方离线时，它以后在握手被拒或问结果时知道（ADR-0050 的状态表）。
                if let Err(e) = notify_removed(&endpoint, addr, &own).await {
                    tracing::info!(error = %e, "移除配对的通知没有送到对方");
                }
            });
        }
        Ok(true)
    }

    /// 名单维护：联邦名单和已配对服务器名里撤掉。
    pub(in crate::peers) fn retract(&self, server_name: &str, endpoint_id: EndpointId) {
        self.server_allowlist.revoke(&endpoint_id);
        self.names
            .send_if_modified(|names| names.remove(server_name));
    }

    /// 对方删了和我们的配对、或者取消了自己发出的请求：删掉它发来的请求；
    /// 配对的记录留着、标成“对方删了”（持久化），联邦名单撤掉。主人移除这一行才真删。
    pub(crate) fn on_removed(&self, from: EndpointId, server_name: &str) {
        let mut inner = self.lock();
        let before = inner.requests.len();
        inner.requests.retain(|request| request.endpoint_id != from);
        if inner.requests.len() != before {
            if let Err(e) = self.save(&inner) {
                tracing::error!(error = %e, "配对记录写不进去");
            }
            tracing::info!(server = %server_name, "对方取消了配对请求");
            return;
        }
        let Some(record) = inner.peers.get_mut(server_name) else {
            // 对方已经是删掉之后的状态（主人移除过，或握手被拒已经标过）：收到通知也不算错。
            return;
        };
        if record.phase != Phase::Paired || record.endpoint_id != from {
            tracing::warn!(
                server = %server_name,
                from = %from.fmt_short(),
                "删除配对的通知和记录对不上，不理"
            );
            return;
        }
        record.phase = Phase::RemovedByPeer;
        if let Err(e) = self.save(&inner) {
            tracing::error!(error = %e, "配对记录写不进去");
        }
        self.retract(server_name, from);
        tracing::info!(server = %server_name, "对方删了和我们的配对，记录留着并标成对方已断开");
    }
}
