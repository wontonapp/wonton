//! 共用夹具：测试的本机 CA 和对端的自签叶、查找表和转发器启动、各校验严格度的 pin 来源，以及等待
//! 离线状态。

use std::{
    collections::BTreeSet,
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use iroh::SecretKey;

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    Issuer, KeyPair, KeyUsagePurpose,
};
use tokio::{sync::watch, time::timeout};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        RootCertStore, ServerConfig,
        crypto::aws_lc_rs::default_provider,
        pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    },
};
use wonton_tunnel::federation::{
    FederationForwarder, ForwarderTls, PeerStates, PeerStatus, PeerVerification, PinSeen,
    PinnedPeerCert, ServerLookup,
};

use super::peer::TlsPeer;
use crate::support::{Timeouts, WAIT, loopback_endpoint};

/// 探活放得很长：TLS 失败写进去的状态不用和探活抢。
pub(super) const PING_INTERVAL: Duration = Duration::from_secs(60);
pub(super) const PING_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) const B_NAME: &str = "b.example.internal";
pub(super) const C_NAME: &str = "c.example.internal";
pub(super) const PAYLOAD: &[u8] = b"federated bytes";
pub(super) const REPLY: &[u8] = b"tuwunel reply";

pub(super) type LocalCertificates = Arc<dyn Fn(&str) -> anyhow::Result<TlsAcceptor> + Send + Sync>;
pub(super) type PeerPins = Arc<dyn Fn(&str) -> Option<PeerVerification> + Send + Sync>;

thread_local! {
    pub(super) static TEST_CA: Arc<TestCa> = Arc::new(TestCa::new());
}

/// 测试的本机 CA：给“本机 Tuwunel 看到的”证书签名。
pub(super) struct TestCa {
    pub(super) cert: CertificateDer<'static>,
    pub(super) issuer: Issuer<'static, KeyPair>,
}

impl TestCa {
    fn new() -> Self {
        let key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::default();
        let mut name = DistinguishedName::new();
        name.push(DnType::CommonName, "tunnel federation test CA");
        params.distinguished_name = name;
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let cert = params.self_signed(&key).unwrap();
        Self {
            cert: cert.der().clone(),
            issuer: Issuer::new(params, key),
        }
    }

    /// 给一个服务器名签一张服务端证书，链里带上 CA。
    fn acceptor(&self, name: &str) -> anyhow::Result<TlsAcceptor> {
        let key = KeyPair::generate()?;
        let leaf = leaf_params(name)?.signed_by(&key, &self.issuer)?;
        let key = PrivatePkcs8KeyDer::from(key.serialize_der()).into();
        server_acceptor(vec![leaf.der().clone(), self.cert.clone()], key)
    }

    pub(super) fn local_certificates(self: &Arc<Self>) -> LocalCertificates {
        let ca = self.clone();
        Arc::new(move |name| ca.acceptor(name))
    }

    pub(super) fn roots(&self) -> RootCertStore {
        let mut roots = RootCertStore::empty();
        roots.add(self.cert.clone()).unwrap();
        roots
    }
}

/// 对端的自签叶；它的公钥指纹就是测试里的 pin。
pub(super) fn cert_for(
    name: &str,
) -> Result<(CertificateDer<'static>, PrivateKeyDer<'static>), rcgen::Error> {
    let key = KeyPair::generate()?;
    let leaf = leaf_params(name)?.self_signed(&key)?;
    Ok((
        leaf.der().clone(),
        PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
    ))
}

pub(super) fn leaf_params(name: &str) -> Result<CertificateParams, rcgen::Error> {
    let mut params = CertificateParams::new(vec![name.to_owned()])?;
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    Ok(params)
}

pub(super) fn server_acceptor(
    chain: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
) -> anyhow::Result<TlsAcceptor> {
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(chain, key)?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// 一张 2000–2001 年的过期叶，链和名字都对。
pub(super) fn expired_leaf(
    name: &str,
) -> Result<(CertificateDer<'static>, PrivateKeyDer<'static>), rcgen::Error> {
    let key = KeyPair::generate()?;
    let mut params = leaf_params(name)?;
    params.not_before = rcgen::date_time_ymd(2000, 1, 1);
    params.not_after = rcgen::date_time_ymd(2001, 1, 1);
    let leaf = params.self_signed(&key)?;
    Ok((
        leaf.der().clone(),
        PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
    ))
}

/// 同 [`expired_leaf`]，但叶由测试 CA 签、链里带 CA：根库钉 CA 时链能过，只剩有效期这一关。
pub(super) fn expired_leaf_signed_by_ca(ca: &TestCa, name: &str) -> TlsAcceptor {
    let key = KeyPair::generate().unwrap();
    let mut params = leaf_params(name).unwrap();
    params.not_before = rcgen::date_time_ymd(2000, 1, 1);
    params.not_after = rcgen::date_time_ymd(2001, 1, 1);
    let leaf = params.signed_by(&key, &ca.issuer).unwrap();
    server_acceptor(
        vec![leaf.der().clone(), ca.cert.clone()],
        PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
    )
    .unwrap()
}

/// 本机转发器：查找表里只有 B。`pins` 决定这台服务器的校验严格度。
pub(super) async fn start_forwarder(peer: &TlsPeer, pins: PeerPins) -> FederationForwarder {
    start_forwarder_with(peer, pins, None).await
}

/// 同 [`start_forwarder`]，另给一个待钉握手成功时的 TOFU 回调。
pub(super) async fn start_forwarder_with(
    peer: &TlsPeer,
    pins: PeerPins,
    pin_seen: Option<PinSeen>,
) -> FederationForwarder {
    let lookup: ServerLookup = {
        let (id, addr) = (peer.id, peer.addr.clone());
        Arc::new(move |name: &str| (name == B_NAME).then(|| (id, addr.clone())))
    };
    let tls = ForwarderTls {
        local_certificates: TEST_CA.with(|ca| ca.local_certificates()),
        peer_pin: pins,
        pin_seen,
    };
    let (_paired, paired) = watch::channel(BTreeSet::from([B_NAME.to_owned()]));
    FederationForwarder::bind(
        loopback_endpoint(SecretKey::generate(), 0, Timeouts::Short).await,
        SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
        lookup,
        paired,
        PING_INTERVAL,
        PING_TIMEOUT,
        Some(tls),
    )
    .await
    .unwrap()
}

pub(super) fn pinned_to(cert: &CertificateDer<'static>) -> PeerPins {
    let pin = PinnedPeerCert::from_der(cert.clone()).unwrap();
    let verification = PeerVerification::Pinned(vec![pin]);
    Arc::new(move |name: &str| (name == B_NAME).then(|| verification.clone()))
}

pub(super) fn pending() -> PeerPins {
    Arc::new(|_: &str| {
        Some(PeerVerification::Pending {
            since_version: Some("0.8.0".to_owned()),
            expired: false,
        })
    })
}

/// 记录查不到：出站按 `unwrap_or` 的待钉缺省走。
pub(super) fn unknown() -> PeerPins {
    Arc::new(|_: &str| None)
}

pub(super) async fn wait_offline(forwarder: &FederationForwarder, name: &str) -> PeerStatus {
    let mut states: watch::Receiver<PeerStates> = forwarder.watch_status();
    timeout(
        WAIT,
        states.wait_for(|states| matches!(states.get(name), Some(PeerStatus::Offline { .. }))),
    )
    .await
    .expect("等待离线状态超时")
    .unwrap()
    .get(name)
    .unwrap()
    .clone()
}
