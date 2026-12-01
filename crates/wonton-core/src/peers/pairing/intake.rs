//! 收对方扫来的码：检查、限频、落盘，两边互发时直接把配对做成。

use std::sync::Arc;

use iroh::EndpointId;
use wonton_tunnel::peer_pair::{PeerIdentity, PeerPairToken, PeerRejectReason, PeerReply};

use super::super::{HOUR_MS, PeerRequest, Peers, Phase, code, now_ms};
use super::delivery::FollowUp;
use crate::secret::random_token;

/// 待处理的请求最多几条（ADR-0050：超出回“对方暂时收不了请求”）。
const MAX_PENDING: usize = 20;

/// 一小时最多收几条新请求（ADR-0050）。
const MAX_PER_HOUR: usize = 10;

impl Peers {
    /// 有人扫了我们的码：验令牌，按限频收下并落盘，回“等对方同意”。两边互相发了请求时直接成立并送结果。
    pub(crate) fn on_scanned(
        self: &Arc<Self>,
        scanner: EndpointId,
        identity: &PeerIdentity,
        token: &PeerPairToken,
    ) -> (PeerReply, Option<FollowUp>) {
        if let Some(refusal) = self.refuse_scan(scanner, identity, token) {
            return (refusal, None);
        }
        let (fresh, mutual) = match self.accept_scan(scanner, identity) {
            Ok(accepted) => accepted,
            Err(refusal) => return (*refusal, None),
        };
        // 对方也扫过我们的码：两边都不用再点，直接把结果送过去。
        let followup: Option<FollowUp> = mutual.then(|| {
            let peers = self.clone();
            let name = identity.server_name.clone();
            let identity = identity.clone();
            Box::pin(async move {
                peers.pair_local(&name, scanner, identity);
            }) as FollowUp
        });
        if let Some(request) = fresh {
            self.notify(&request);
            tracing::info!(server = %identity.server_name, "对方扫了我们的码，等主人同意");
        }
        (
            PeerReply::AwaitingApproval {
                identity: self.own_identity(),
            },
            followup,
        )
    }

    /// 收下之前的检查：扫自己、自报的身份对不上、令牌不对、已经配对过、名字被别的 endpoint 占着、
    /// 主人拒绝过。都不拦时为空。
    fn refuse_scan(
        &self,
        scanner: EndpointId,
        identity: &PeerIdentity,
        token: &PeerPairToken,
    ) -> Option<PeerReply> {
        let error =
            |reason: PeerRejectReason, message: String| PeerReply::Error { reason, message };
        if identity.server_name == self.own.server_name || scanner == self.tunnel.endpoint.id() {
            return Some(error(
                PeerRejectReason::SelfPairing,
                "扫了自己的服务器".to_owned(),
            ));
        }
        if identity.server_name.trim().is_empty() || !owner_matches(identity) {
            return Some(error(
                PeerRejectReason::BadRequest,
                format!("报的用户 ID {} 不在服务器名下", identity.owner_user_id),
            ));
        }
        let inner = self.lock();
        if let Err(reject) = code::verify(&inner.token, token) {
            return Some(error(reject.reason, reject.message));
        }
        match inner.peers.get(&identity.server_name) {
            Some(record) if record.phase == Phase::Paired => {
                return Some(error(
                    PeerRejectReason::AlreadyPaired,
                    format!("和 {} 已经配对过", identity.server_name),
                ));
            }
            // 名字被另一个 endpoint 占着（包括“对方已断开连接”的记录）。
            Some(record) if record.endpoint_id != scanner => {
                return Some(error(
                    PeerRejectReason::AlreadyPaired,
                    format!("{} 这个名字已经被另一台服务器占用", identity.server_name),
                ));
            }
            _ => {}
        }
        inner
            .rejected
            .iter()
            .any(|row| row.endpoint_id == scanner)
            .then(|| {
                error(
                    PeerRejectReason::Rejected,
                    "主人拒绝过这台服务器，还没撤销".to_owned(),
                )
            })
    }

    /// 收下一条请求并落盘。同一台服务器再发只更新那一条，不新收、不再提醒。
    /// 返回新收的那一条（更新时为空）和“两边互相发了请求”。
    fn accept_scan(
        &self,
        scanner: EndpointId,
        identity: &PeerIdentity,
    ) -> Result<(Option<PeerRequest>, bool), Box<PeerReply>> {
        let mut inner = self.lock();
        let mutual = inner
            .peers
            .get(&identity.server_name)
            .is_some_and(|record| {
                record.phase == Phase::AwaitingPeer && record.endpoint_id == scanner
            });
        if let Some(request) = inner
            .requests
            .iter_mut()
            .find(|row| row.endpoint_id == scanner)
        {
            request.server_name = identity.server_name.clone();
            request.owner_user_id = identity.owner_user_id.clone();
            request.owner_display_name = identity.owner_display_name.clone();
            request.relays = identity.relays.clone();
            request.addrs = identity.addrs.clone();
            request.received_at_ms = now_ms();
            if let Err(e) = self.save(&inner) {
                tracing::error!(error = %e, "配对记录写不进去");
            }
            return Ok((None, mutual));
        }
        let now = now_ms();
        inner.received.retain(|at| at.saturating_add(HOUR_MS) > now);
        if inner.requests.len() >= MAX_PENDING || inner.received.len() >= MAX_PER_HOUR {
            return Err(Box::new(PeerReply::Error {
                reason: PeerRejectReason::TooManyRequests,
                message: "待处理的请求满了或者这一小时收得太多".to_owned(),
            }));
        }
        inner.received.push(now);
        let request = PeerRequest {
            id: random_token(),
            endpoint_id: scanner,
            server_name: identity.server_name.clone(),
            owner_user_id: identity.owner_user_id.clone(),
            owner_display_name: identity.owner_display_name.clone(),
            relays: identity.relays.clone(),
            addrs: identity.addrs.clone(),
            received_at_ms: now,
        };
        inner.requests.push(request.clone());
        if self.save(&inner).is_err() {
            return Err(Box::new(PeerReply::Error {
                reason: PeerRejectReason::ServerError,
                message: "服务器写配对记录失败，稍后再试".to_owned(),
            }));
        }
        Ok((Some(request), mutual))
    }
}

/// 自报的用户 ID 必须在自报的服务器名下（ADR-0050）。
fn owner_matches(identity: &PeerIdentity) -> bool {
    let suffix = format!(":{}", identity.server_name);
    identity.owner_user_id.starts_with('@')
        && identity.owner_user_id.len() > suffix.len()
        && identity.owner_user_id.ends_with(&suffix)
}
