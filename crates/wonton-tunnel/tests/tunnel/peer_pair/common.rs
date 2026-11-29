//! 配对双方的替身处理方：出码方记令牌、已配对和扫进来的请求，扫码方记收到的结果和删除通知。

use std::sync::Mutex;

use iroh::EndpointId;
use wonton_tunnel::pair::{PairHandler, PairResponse, RejectReason};
use wonton_tunnel::peer_pair::{
    PeerCertificate, PeerIdentity, PeerPairHandler, PeerPairToken, PeerRejectReason, PeerReply,
};

/// 出码方的令牌和请求表。码长期有效，同一台服务器同时只有一条请求。
#[derive(Debug)]
pub(super) struct Issuer {
    server_name: String,
    pub(super) token: PeerPairToken,
    /// 已配对的（endpoint ID，服务器名）。
    pub(super) paired: Mutex<Vec<(EndpointId, String)>>,
    /// 扫进来的请求：扫码方的 endpoint ID、身份和能被回连的地址。
    pub(super) scanned: Mutex<Vec<(EndpointId, PeerIdentity)>>,
    /// 主人拒绝过的 endpoint ID。
    pub(super) rejected: Mutex<Vec<EndpointId>>,
    /// 主人的回答：还没回答时为空。
    pub(super) answer: Mutex<Option<bool>>,
    /// 收到的证书：来源、证书和是不是回执。
    pub(super) certificates: Mutex<Vec<(EndpointId, PeerCertificate, bool)>>,
}

impl Issuer {
    pub(super) fn new() -> Self {
        Self {
            server_name: "issuer.example".to_owned(),
            token: PeerPairToken::from_bytes([7; 16]),
            paired: Mutex::new(Vec::new()),
            scanned: Mutex::new(Vec::new()),
            rejected: Mutex::new(Vec::new()),
            answer: Mutex::new(None),
            certificates: Mutex::new(Vec::new()),
        }
    }

    pub(super) fn own_identity(&self) -> PeerIdentity {
        PeerIdentity {
            server_name: self.server_name.clone(),
            owner_user_id: "@alex:issuer.example".to_owned(),
            owner_display_name: "Alex".to_owned(),
            relays: Vec::new(),
            addrs: Vec::new(),
        }
    }
}

impl PeerPairHandler for Issuer {
    fn certificate(&self, from: EndpointId, certificate: &PeerCertificate, ack: bool) {
        self.certificates
            .lock()
            .unwrap()
            .push((from, certificate.clone(), ack));
    }

    fn scanned(
        &self,
        scanner: EndpointId,
        identity: &PeerIdentity,
        token: &PeerPairToken,
    ) -> PeerReply {
        if identity.server_name == self.server_name {
            return PeerReply::Error {
                reason: PeerRejectReason::SelfPairing,
                message: "扫了自己的服务器".to_owned(),
            };
        }
        if *token != self.token {
            return PeerReply::Error {
                reason: PeerRejectReason::CodeRevoked,
                message: "这张码已经作废".to_owned(),
            };
        }
        if self.rejected.lock().unwrap().contains(&scanner) {
            return PeerReply::Error {
                reason: PeerRejectReason::Rejected,
                message: "主人拒绝过这台服务器".to_owned(),
            };
        }
        if self
            .paired
            .lock()
            .unwrap()
            .iter()
            .any(|(id, name)| *id == scanner || name == &identity.server_name)
        {
            return PeerReply::Error {
                reason: PeerRejectReason::AlreadyPaired,
                message: "已经配对过".to_owned(),
            };
        }
        // 同一台服务器再发只更新那一条。
        let mut scanned = self.scanned.lock().unwrap();
        match scanned.iter_mut().find(|(id, _)| *id == scanner) {
            Some(entry) => entry.1 = identity.clone(),
            None => scanned.push((scanner, identity.clone())),
        }
        PeerReply::AwaitingApproval {
            identity: self.own_identity(),
        }
    }

    fn outcome(&self, scanner: EndpointId) -> PeerReply {
        match *self.answer.lock().unwrap() {
            Some(true) => PeerReply::Approved {
                identity: self.own_identity(),
            },
            Some(false) => PeerReply::Declined,
            None if self
                .scanned
                .lock()
                .unwrap()
                .iter()
                .any(|(id, _)| *id == scanner) =>
            {
                PeerReply::Pending
            }
            None => PeerReply::UnknownRequest,
        }
    }

    fn expecting_decision(&self, _: &EndpointId) -> bool {
        false
    }

    fn decision(&self, _: EndpointId, _: bool, _: &PeerIdentity) {}

    fn removed(&self, _: EndpointId, _: &str) {}
}

impl PairHandler for Issuer {
    fn pair(&self, _: EndpointId, _: &wonton_tunnel::pair::PairingSecret, _: &str) -> PairResponse {
        PairResponse::Rejected {
            reason: RejectReason::Closed,
            message: "测试不开设备配对".into(),
        }
    }
}

/// 扫码方的状态：在等谁的结果、收到的结果和删除通知。
#[derive(Debug, Default)]
pub(super) struct Scanner {
    /// 我们扫过的出码方 endpoint ID（码里带来的）。
    pub(super) expecting: Mutex<Vec<EndpointId>>,
    pub(super) decisions: Mutex<Vec<(EndpointId, bool, PeerIdentity)>>,
    pub(super) removed: Mutex<Vec<(EndpointId, String)>>,
}

impl PeerPairHandler for Scanner {
    fn scanned(&self, _: EndpointId, _: &PeerIdentity, _: &PeerPairToken) -> PeerReply {
        PeerReply::Error {
            reason: PeerRejectReason::BadRequest,
            message: "扫码方不该收到扫码".to_owned(),
        }
    }

    fn outcome(&self, _: EndpointId) -> PeerReply {
        PeerReply::UnknownRequest
    }

    fn expecting_decision(&self, from: &EndpointId) -> bool {
        self.expecting.lock().unwrap().contains(from)
    }

    fn decision(&self, from: EndpointId, approved: bool, identity: &PeerIdentity) {
        self.decisions
            .lock()
            .unwrap()
            .push((from, approved, identity.clone()));
    }

    fn certificate(&self, _: EndpointId, _: &PeerCertificate, _: bool) {}

    fn removed(&self, from: EndpointId, server_name: &str) {
        self.removed
            .lock()
            .unwrap()
            .push((from, server_name.to_owned()));
    }
}

impl PairHandler for Scanner {
    fn pair(&self, _: EndpointId, _: &wonton_tunnel::pair::PairingSecret, _: &str) -> PairResponse {
        PairResponse::Rejected {
            reason: RejectReason::Closed,
            message: "测试不开设备配对".into(),
        }
    }
}
