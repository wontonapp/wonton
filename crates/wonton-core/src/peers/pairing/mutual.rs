//! 两边互相发了请求：配对直接成立，把结果送给对方。

use std::sync::Arc;

use iroh::EndpointId;
use wonton_tunnel::peer_pair::PeerIdentity;

use super::super::{Peers, Phase, PinState, endpoint_addr, now_ms};
use super::delivery::deliver_with_retries;

impl Peers {
    pub(in crate::peers) fn pair_local(
        self: &Arc<Self>,
        server_name: &str,
        endpoint: EndpointId,
        identity: PeerIdentity,
    ) {
        {
            let mut inner = self.lock();
            let Some(record) = inner.peers.get_mut(server_name) else {
                return;
            };
            if record.phase == Phase::Paired {
                return;
            }
            record.phase = Phase::Paired;
            record.endpoint_id = endpoint;
            record.relays = identity.relays.clone();
            record.addrs = identity.addrs.clone();
            record.owner_user_id = identity.owner_user_id.clone();
            record.owner_display_name = identity.owner_display_name.clone();
            record.pin_state = if record.peer_pin.is_empty() {
                PinState::starting_now()
            } else {
                PinState::Pinned
            };
            record.paired_at_ms = now_ms();
            // 成立以后这条请求就处理完了：不再列出，也不占待处理的名额。
            inner.requests.retain(|row| row.endpoint_id != endpoint);
            inner.rejected.retain(|row| row.endpoint_id != endpoint);
            if let Err(e) = self.save(&inner) {
                tracing::error!(error = %e, "配对记录写不进去");
                return;
            }
            // 对方一收下结果就会开始探活：先把它放进入站名单。自己的探活等结果送到再加，
            // 免得赶在对方把本机放进名单之前探活（同 `approve` 的先后）。
            self.server_allowlist.allow(endpoint);
        }
        tracing::info!(server = %server_name, "两边互相发了请求，配对直接成立");
        let peers = self.clone();
        let own = self.own_identity();
        let name = server_name.to_owned();
        let addr = endpoint_addr(endpoint, &identity.relays, &identity.addrs);
        tokio::spawn(async move {
            // 对方还要收下这条结果：送不到也不影响本机，对方回头来问就成立。
            deliver_with_retries(&peers.tunnel.endpoint, addr, true, own).await;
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
    }
}
