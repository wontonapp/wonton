//! 主人同意、拒绝一条请求，以及撤销拒绝。

use std::sync::Arc;

use wonton_protocol::PeerError;

use super::super::{PeerRecord, Peers, Phase, PinState, RejectedRequest, now_ms};
use super::delivery::deliver_with_retries;
use super::errors::storage_failed;

impl Peers {
    /// 同意一条请求：记成已配对、放进名单，把结果送给对方（对方也记成已配对），结果送出后再让转发组件开始探活。
    ///
    /// 顺序要紧：对方一收下结果就会回送一条结果并开始探活，所以要先把对方放进本机的入站名单，再送结果；
    /// 本机自己的探活由已配对名单触发，等结果送出（或确认送不到）之后再加，否则会赶在对方把本机放进
    /// 名单之前探活，第一次就被拒。
    pub async fn approve(self: &Arc<Self>, id: &str) -> Result<(), PeerError> {
        let request = {
            let mut inner = self.lock();
            let Some(index) = inner.requests.iter().position(|row| row.id == id) else {
                return Err(PeerError::RequestNotFound);
            };
            let request = inner.requests[index].clone();
            if let Some(record) = inner.peers.get(&request.server_name)
                && record.endpoint_id != request.endpoint_id
            {
                return Err(PeerError::AlreadyPaired);
            }
            inner.requests.remove(index);
            inner
                .rejected
                .retain(|row| row.endpoint_id != request.endpoint_id);
            inner.peers.insert(
                request.server_name.clone(),
                PeerRecord {
                    server_name: request.server_name.clone(),
                    endpoint_id: request.endpoint_id,
                    relays: request.relays.clone(),
                    addrs: request.addrs.clone(),
                    owner_user_id: request.owner_user_id.clone(),
                    owner_display_name: request.owner_display_name.clone(),
                    paired_at_ms: now_ms(),
                    phase: Phase::Paired,
                    last_connected_ms: None,
                    peer_pin: Vec::new(),
                    pin_state: PinState::starting_now(),
                },
            );
            self.server_allowlist.allow(request.endpoint_id);
            if let Err(e) = self.save(&inner) {
                tracing::error!(error = %e, "配对记录写不进去");
            }
            request
        };
        tracing::info!(server = %request.server_name, "同意了和对方服务器的配对");
        let peers = self.clone();
        let own = self.own_identity();
        let addr = request.endpoint_addr();
        let name = request.server_name.clone();
        tokio::spawn(async move {
            if !deliver_with_retries(&peers.tunnel.endpoint, addr, true, own).await {
                tracing::warn!(
                    server = %name,
                    "配对结果没有送到对方：对方来问结果时会知道"
                );
            }
            peers.send_certificate(&name, false).await;
            let still_paired = peers
                .lock()
                .peers
                .get(&name)
                .is_some_and(|record| record.phase == Phase::Paired);
            if still_paired {
                peers.names.send_if_modified(|names| names.insert(name));
            }
        });
        Ok(())
    }

    /// 拒绝一条请求：记进“已拒绝”（按 endpoint ID），把结果送给对方。
    pub async fn reject(self: &Arc<Self>, id: &str) -> Result<(), PeerError> {
        let request = {
            let mut inner = self.lock();
            let Some(index) = inner.requests.iter().position(|row| row.id == id) else {
                return Err(PeerError::RequestNotFound);
            };
            let request = inner.requests.remove(index);
            inner.rejected.push(RejectedRequest {
                id: request.id.clone(),
                endpoint_id: request.endpoint_id,
                server_name: request.server_name.clone(),
                owner_user_id: request.owner_user_id.clone(),
                owner_display_name: request.owner_display_name.clone(),
                rejected_at_ms: now_ms(),
            });
            if let Err(e) = self.save(&inner) {
                tracing::error!(error = %e, "配对记录写不进去");
            }
            request
        };
        tracing::info!(server = %request.server_name, "拒绝了和对方服务器的配对");
        let peers = self.clone();
        let own = self.own_identity();
        let addr = request.endpoint_addr();
        tokio::spawn(async move {
            deliver_with_retries(&peers.tunnel.endpoint, addr, false, own).await;
        });
        Ok(())
    }

    /// 撤销一次拒绝：对方再发就照常收下。
    pub async fn unreject(&self, id: &str) -> Result<(), PeerError> {
        let mut inner = self.lock();
        let before = inner.rejected.len();
        inner.rejected.retain(|row| row.id != id);
        if inner.rejected.len() == before {
            return Err(PeerError::RequestNotFound);
        }
        self.save(&inner)
            .map_err(|e| storage_failed(e, "配对记录写不进去"))
    }
}
