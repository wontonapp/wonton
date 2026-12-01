//! 配对的业务流程：收请求、扫码、同意拒绝、问结果、删配对，以及隧道上 [`PeerPairHandler`] 的实现。
//!
//! 删配对分两种：主人移除（记录真删，通知对方一次，尽力而为）和对方删了（记录留着、标成对方已断开，
//! 等主人移除）。重新配对时，标过的记录被新记录替换。
//!
//! [`PeerPairHandler`] 的方法由隧道在连接上同步调用，配对的后续（送结果、落记录）是异步的，
//! 所以真正的方法挂在 `Arc<Peers>` 上，由 [`PeerPairing`] 包装后交给隧道，后续任务克隆这个 Arc。

mod decision;
mod delivery;
mod errors;
mod intake;
mod mutual;
mod removal;

pub(super) use delivery::FollowUp;
pub(super) use errors::{reject_to_peer_error, storage_failed};

use std::sync::Arc;

use iroh::EndpointId;
use wonton_tunnel::peer_pair::{
    PeerCertificate, PeerIdentity, PeerPairHandler, PeerPairToken, PeerReply,
};

use super::Peers;

/// 隧道用的包装：同步地应答，把异步的后续交给 tokio。挂在 iroh router 上：
/// `PeerPairProtocol::new(Arc::new(PeerPairing(peers.clone())))`。
#[derive(Debug)]
pub struct PeerPairing(pub Arc<Peers>);

impl PeerPairHandler for PeerPairing {
    fn scanned(
        &self,
        scanner: EndpointId,
        identity: &PeerIdentity,
        token: &PeerPairToken,
    ) -> PeerReply {
        let (reply, followup) = self.0.on_scanned(scanner, identity, token);
        if let Some(followup) = followup {
            tokio::spawn(followup);
        }
        reply
    }

    fn outcome(&self, scanner: EndpointId) -> PeerReply {
        self.0.on_outcome(scanner)
    }

    fn expecting_decision(&self, from: &EndpointId) -> bool {
        self.0.on_expecting_decision(from)
    }

    fn decision(&self, from: EndpointId, approved: bool, identity: &PeerIdentity) {
        if let Some(followup) = self.0.on_decision(from, approved, identity) {
            tokio::spawn(followup);
        }
    }

    fn removed(&self, from: EndpointId, server_name: &str) {
        self.0.on_removed(from, server_name);
    }

    fn certificate(&self, from: EndpointId, certificate: &PeerCertificate, ack: bool) {
        self.0.on_certificate(from, certificate, ack);
    }
}
