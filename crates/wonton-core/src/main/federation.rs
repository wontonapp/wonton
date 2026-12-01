//! 服务器配对与联邦转发（ADR-0050）。

use super::*;

/// 联邦转发组件对每台对方服务器的探活周期和超时。Tuwunel 的联邦请求是并发的，断了的连接靠下一次
/// 使用或探活重连（ADR-0050）。
const FEDERATION_PING_INTERVAL: Duration = Duration::from_secs(30);
const FEDERATION_PING_TIMEOUT: Duration = Duration::from_secs(10);

/// 服务器配对与联邦转发（ADR-0050）：没接 Matrix 的核心返回三个空。
///
/// 返回的转发器由调用方持有到核心退出：`FederationForwarder` 一停，出站转发和探活就全停了。
#[allow(clippy::type_complexity)]
pub(super) async fn open_peers_and_federation(
    cfg: &Config,
    owner: &Arc<OwnerStore>,
    tunnel: &Tunnel,
    notices: &Option<Arc<NoticeRoom>>,
    manager: &Arc<PluginManager>,
) -> anyhow::Result<(
    Option<Arc<peers::Peers>>,
    Option<FederationProtocol>,
    Option<FederationForwarder>,
)> {
    let Some(matrix) = &cfg.matrix else {
        return Ok((None, None, None));
    };
    let owner_display_name: Arc<dyn Fn() -> String + Send + Sync> = {
        let owner = Arc::clone(owner);
        Arc::new(move || owner.owner().display_name)
    };
    let peers = peers::Peers::open(
        cfg.core_state_dir().join("peers.json"),
        peers::OwnIdentity {
            server_name: matrix.server_name.clone(),
            owner_user_id: format!("@{}:{}", cfg.username, matrix.server_name),
        },
        tunnel.clone(),
        notices
            .clone()
            .map(|notices| notices as Arc<dyn peers::OwnerNotices>),
        owner_display_name,
        {
            let manager = manager.clone();
            Arc::new(move || manager.owner_languages())
        },
    )
    .context("读取服务器配对记录")?;
    // 本机对外出示的证书（ADR-0112）：装了证书材料就必须读得出来，读不出来按启动失败。
    match std::env::var_os("WONTON_PEER_TLS_DIR").filter(|dir| !dir.is_empty()) {
        Some(dir) => {
            peers.set_own_certificate(peers::load_own_certificate(std::path::Path::new(&dir))?)
        }
        None => tracing::info!("没有 WONTON_PEER_TLS_DIR，配对不互换证书"),
    }
    // 联邦转发：入站协议挂在隧道的 endpoint 上，出站是给 Tuwunel 用的 CONNECT 代理。上游地址按连接现
    // 解析（入口容器运行时会被对账重建，启动时钉死 SocketAddr 会在重建后断流）。
    let protocol = FederationProtocol::new(
        peers.server_allowlist().clone(),
        cfg.matrix_federation_addr.clone(),
    );
    let lookup = peers.clone();
    let listen = federation_addrs::listen(&cfg.federation_listen).await?;
    let tls = cfg
        .peer_tls_dir
        .as_deref()
        .map(|dir| {
            let pin_peers = peers.clone();
            let pins: PeerPinLookup = Arc::new(move |name: &str| pin_peers.tls_verification(name));
            let tofu_peers = peers.clone();
            let pin_seen: PinSeen =
                Arc::new(
                    move |name: &str, der: Vec<u8>| match PeerCertificate::from_der(der) {
                        Ok(certificate) => {
                            tofu_peers.tofu_pin(name, &certificate);
                        }
                        Err(error) => {
                            tracing::warn!(server = %name, %error, "握手里的证书解析不了，不钉");
                        }
                    },
                );
            federation_tls::forwarder(dir, pins, Some(pin_seen))
        })
        .transpose()?;
    let forwarder = FederationForwarder::bind(
        tunnel.endpoint.clone(),
        listen,
        Arc::new(move |name: &str| sharing_start::paired_target(&lookup, name)),
        peers.paired_names(),
        FEDERATION_PING_INTERVAL,
        FEDERATION_PING_TIMEOUT,
        tls,
    )
    .await
    .with_context(|| format!("联邦转发组件监听 {}", cfg.federation_listen))?;
    tracing::info!(
        listen = %forwarder.listen_addr(),
        upstream = %cfg.matrix_federation_addr,
        "联邦转发已启动"
    );
    peers.attach_forwarder(forwarder.watch_status());
    Ok((Some(peers), Some(protocol), Some(forwarder)))
}

/// 隧道 endpoint 上除隧道和设备配对外的协议：联邦入站和服务器配对（ADR-0050）。
pub(super) fn extra_protocols(
    peers: Option<Arc<peers::Peers>>,
    federation: Option<FederationProtocol>,
    sharing: sharing_start::LimitedShares,
) -> Vec<(&'static [u8], Box<dyn iroh::protocol::DynProtocolHandler>)> {
    let mut extra: Vec<(&'static [u8], Box<dyn iroh::protocol::DynProtocolHandler>)> = Vec::new();
    if let (Some(protocol), Some(peers)) = (federation, peers) {
        extra.push((FEDERATION_ALPN, Box::new(protocol) as _));
        extra.push((
            PEER_PAIR_ALPN,
            Box::new(PeerPairProtocol::new(Arc::new(
                peers::pairing::PeerPairing(peers),
            ))) as _,
        ));
    }
    extra.push((wonton_protocol::SHARE_ALPN, Box::new(sharing) as _));
    extra
}
