//! 网关装配：把推送、MCP 总线、文件、配对等部件接上。

use super::*;

/// 把网关装起来：确认卡片、文件、配对这些部件都接上（ADR-0004）。
#[allow(clippy::too_many_arguments)]
pub(super) fn open_gateway(
    cfg: &Config,
    owner: Arc<OwnerStore>,
    owner_token: String,
    members: Arc<Members>,
    roles: Arc<Roles>,
    manager: Arc<PluginManager>,
    hydra: Option<(Hydra, String)>,
    http: HttpClient,
    tunnel: Tunnel,
    system_http: HttpClient,
    matrix: Option<Arc<Matrix>>,
    push: Arc<Push>,
    bus: Arc<mcp::Bus>,
    notices: Option<Arc<NoticeRoom>>,
    files: Arc<Files>,
    media: Arc<wonton_core::media::Media>,
    audit: Arc<Audit>,
    upgrades: Arc<Upgrades>,
    peers: Option<Arc<peers::Peers>>,
    friends: Arc<Friends>,
    federation_blocks: Option<Arc<FederationBlocks>>,
    sharing: Arc<wonton_core::gateway::sharing::Sharing>,
    contacts: Option<Arc<wonton_core::contacts::Contacts>>,
    clients: Option<Arc<wonton_core::clients::domain::Domain>>,
    agent_chains: Arc<AgentChains>,
    entry: Option<Arc<wonton_core::entry_access::EntryAdmin>>,
    public_access: Arc<std::sync::atomic::AtomicBool>,
) -> Arc<Gateway> {
    Arc::new(
        Gateway::new(
            cfg.public.clone(),
            owner,
            owner_token,
            members,
            manager,
            hydra,
            http,
            tunnel,
        )
        .with_roles(roles)
        .with_system_http(system_http)
        .with_matrix(matrix)
        .with_send_limiter(Arc::new(gateway::SendLimiter::new(cfg.send_limits.clone())))
        .with_people_limiter(Arc::new(gateway::people_limits::PeopleLimiter::new(
            cfg.people_limits,
        )))
        .with_push(Some(push))
        .with_mcp(Some(bus.endpoint()))
        .with_notices(notices)
        .with_files(Some(files))
        .with_media(Some(media))
        .with_audit(Some(audit))
        .with_tusd(cfg.tusd.clone())
        .with_upgrades(Some(upgrades))
        .with_peers(peers)
        .with_friends(Some(friends))
        .with_contacts(contacts)
        .with_agent_chains(Some(agent_chains))
        .with_federation_blocks(federation_blocks)
        .with_sharing(Some(sharing))
        .with_clients(clients)
        .with_entry(entry)
        .with_public_access_flag(public_access),
    )
}
