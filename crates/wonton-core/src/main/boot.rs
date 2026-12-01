//! 核心启动：监听先建好，再按顺序装配插件、隧道、网关。

use super::*;
use crate::federation::open_peers_and_federation;
use crate::gateway_setup::open_gateway;
use crate::lifecycle::open_upgrades;
use crate::mailbox_startup::{open_mailpit, start_mailpit};

/// 网关监听先建好再装配：核对插件时的一次性服务要连核心，连接先在内核队列等着。
#[allow(clippy::too_many_lines)] // 启动顺序就是一串有先后的接线，拆开会把顺序藏进多个函数。
pub(super) async fn serve() -> anyhow::Result<()> {
    tracing::info!(version = build_info::version(), commit = %BUILD_COMMIT, "核心启动");
    let cfg = Config::from_env()?.lock_owner()?;
    tracing::info!(owner = %cfg.username, "主人的用户名已核对");
    let owner = OwnerStore::open(&cfg.core_state_dir())?;
    serve::check_host_dev(&cfg)?;
    let engine = serve::plugin_engine(&cfg)?;
    let docker = engine.check_server().await.context("连接 Docker")?;
    tracing::info!(version = %docker.version, arch = %docker.arch, "Docker 已连接");

    let owner_token = serve::owner_token(&cfg)?;
    let members = Arc::new(Members::open(cfg.core_state_dir().join("members.json"))?);
    let roles = Arc::new(Roles::open(cfg.core_state_dir().join("roles.json"))?);
    let mailpit = open_mailpit(&cfg, &engine, members.clone())?;
    // 监听先建起来：核心启动时核对插件，渲染变了会重建容器，里面的一次性服务（比如登记 OIDC 源）要经核心
    // 的地址访问核心。网关这时还没开始接，连接先进内核的队列等着。
    let listener = serve::open_listener(cfg.listen).await?;

    let upgrades = open_upgrades(&cfg, &engine);
    let sharing_registries = sharing_start::Registries::open(&cfg, roles.clone())?;
    let (http, system_http, hydra, matrix) =
        serve::open_clients(&cfg, &engine, &sharing_registries).await?;
    let hydra_for_manager = hydra.as_ref().map(|(h, _)| h.clone());
    let (manager, images) = serve::start_plugin_manager(
        &cfg,
        engine.clone(),
        upgrades.clone(),
        &http,
        hydra_for_manager,
        &matrix,
        owner.clone(),
        members.clone(),
        roles.clone(),
        &sharing_registries,
        mailpit.clone(),
    )
    .await?;
    let friends = sharing_registries.friends.clone();
    let federation_blocks = serve::open_federation_blocks(&cfg)?;
    let audit = Arc::new(Audit::new(cfg.core_state_dir().join("audit.jsonl")));
    let notices = serve::notice_room(&cfg, matrix.as_ref(), serve::owner_languages(&manager));
    // 隧道先起：确认卡片的开卡推送要用推送登记表和 endpoint ID（ADR-0016）。
    let tunnel = serve::bind_tunnel(&cfg, &manager, members.clone()).await?;
    let push = Arc::new(serve::open_push(&cfg, &tunnel, &manager)?);
    // Bot 调用的确认卡片（ADR-0016）。
    let bus = serve::mcp_bus(&cfg, manager.clone(), audit.clone(), push.clone());
    let server_name = cfg
        .matrix
        .as_ref()
        .map_or_else(|| cfg.public.base_domain.clone(), |m| m.server_name.clone());
    serve::attach_identity(
        &bus,
        matrix.as_ref(),
        &cfg,
        server_name,
        members.clone(),
        roles.clone(),
        push.clone(),
    );
    bus.attach_help(serve::help_docs(&cfg, manager.clone(), upgrades.clone()));
    let host = Arc::new(
        CoreHost::new(manager.clone(), bus.upstreams(), notices.clone()).with_people(
            members.clone(),
            roles.clone(),
            tunnel.devices.clone(),
            cfg.username.clone(),
            matrix.clone(),
            cfg.core_state_dir(),
        ),
    );
    let files = serve::open_files(&cfg, host, http.clone(), audit.clone(), images)?;
    bus.attach_files(files.clone());
    files.spawn_sweeper();
    let media = Arc::new(wonton_core::media::Media::open(
        &cfg.core_state_dir().join("media"),
        manager.clone(),
        http.clone(),
    )?);
    // 入口容器先对账：把上一版 compose 容器认领掉、按设置把入口建好，主人打开的公网入口和联邦 TLS 前端
    // 才在服务。失败按类别记日志、照常启动（不挡核心），带退避的重试在入口的运行循环里；入站联邦的
    // 上游地址按连接现解析，入口容器不在时那条流连不上、核心照常服务。
    // 公网访问总开关（ADR-0090 第 2 节）：运行循环、网关和配对状态都读它。
    let access = Arc::new(wonton_core::entry_access::EntryAccess::open(
        cfg.core_state_dir().join("entry-access.json"),
    )?);
    let entry = serve::start_entry_runtime(&cfg, &engine, &access).await;
    // 服务器配对与联邦转发（ADR-0050）：没接 Matrix 的核心没有它们。
    let (peers, federation, _forwarder) =
        open_peers_and_federation(&cfg, &owner, &tunnel, &notices, &manager).await?;
    let forwarder = _forwarder.map(Arc::new);
    if let Some(peers) = &peers {
        peers.attach_public_access(access.clone());
    }
    let sharing = sharing_registries.service(peers.clone(), forwarder.clone())?;
    // Tuwunel 的名单和 hosts 跟着配对走（ADR-0050）。
    serve::spawn_federation_config(
        matrix.as_ref(),
        &cfg,
        &peers,
        &notices,
        federation_blocks.clone(),
    );
    let clients = serve::open_domain(&cfg, &engine, &notices)?;
    let entry_admin = cfg.install_dir.as_ref().map(|dir| {
        Arc::new(wonton_core::entry_access::EntryAdmin::new(
            access.clone(),
            entry.clone(),
            dir.clone(),
        ))
    });

    let contacts = serve::open_contacts(
        &cfg,
        (&manager, &members, &owner),
        Some(push.clone()),
        matrix.as_ref(),
        peers.as_ref(),
    )?;
    if let Some(contacts) = &contacts {
        bus.attach_contacts(contacts.clone());
    }
    // 调用链（ADR-0061 第 10 节）：账本、出箱和设置接上总线和网关。上限卡片从这里发。
    let agent_chains = serve::open_agent_chains(&cfg, &bus)?;
    bus.attach_agent_chains(agent_chains.clone());
    let upgrades_after_serve = upgrades.clone();
    let gateway = open_gateway(
        &cfg,
        owner,
        owner_token,
        members,
        roles,
        manager.clone(),
        hydra,
        http,
        tunnel.clone(),
        system_http.clone(),
        matrix,
        push,
        bus,
        notices.clone(),
        files,
        media,
        audit,
        upgrades,
        peers.clone(),
        friends,
        federation_blocks,
        sharing,
        contacts,
        clients.clone(),
        agent_chains,
        entry_admin,
        access.public_access_flag(),
    );
    manager.attach_clients_gateway(&gateway);
    if let Err(error) = wonton_core::entry_runtime::reconcile_clients(&gateway).await {
        tracing::warn!(%error, "启动时客户端入口配置未对上，运行循环会重试");
    }
    if let (Some(containers), Some(clients)) = (entry, clients) {
        wonton_core::entry_runtime::spawn(
            containers,
            access.clone(),
            clients,
            notices.clone(),
            Some(gateway.clone()),
        );
    }
    let _mail_worker = start_mailpit(&cfg, mailpit.as_ref(), system_http, gateway.clone())?;
    serve::run_gateway(
        &cfg,
        listener,
        tunnel,
        (peers, federation),
        gateway,
        (manager, upgrades_after_serve),
    )
    .await
}
