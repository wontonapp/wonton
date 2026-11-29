//! 主 compose 的生成：挂载、网络、环境与解析器。

use std::path::Path;

use anyhow::Context;
use serde_json::{Value, json};

use crate::entry_settings::EntrySettings;

pub fn render(
    base: &str,
    settings: Option<&EntrySettings>,
    _install_dir: &Path,
) -> anyhow::Result<String> {
    let mut compose: Value = serde_saphyr::from_str(base)?;
    // 信任包（ADR-0112）只读挂给 Tuwunel：核心对本机 Tuwunel 出示的证书由本机 CA 签，它按这份证书包验证。
    compose["services"]["tuwunel"]["volumes"] = json!([
        "tuwunel:/var/lib/tuwunel",
        "${WONTON_INSTALL_DIR}/secrets/tuwunel:/etc/tuwunel:ro",
        "${WONTON_INSTALL_DIR}/secrets/peer-tls:/etc/wonton-peer-tls:ro"
    ]);
    compose["services"]["tuwunel"]["environment"]["SSL_CERT_FILE"] = json!(format!(
        "{}/{}",
        crate::peer_tls::TUWUNEL_DIR,
        crate::peer_tls::TRUST
    ));
    // 运行时签发：核心经 PUT 收设置后写 `entry/`（CSR、ACME 账号、dns.env），lego 容器按宿主路径绑挂
    // `entry/acme` 和 `entry/requests/`。核心容器里必须看得到同一个宿主目录，不然签发的产物只落进容器
    // 可写层，lego 拿不到 CSR；CA 文件在 `entry-input/` 里，核心也要读。挂载本身不依赖 settings，
    // 提前返回会把这一步整个跳掉。
    // 联邦名单（`secrets/tuwunel/wonton-fed.toml`）由核心原地重写，整份 `secrets` 却是只读挂的：
    // 单独把 Tuwunel 那一层按读写再挂一次，别的机密（Matrix 签发私钥、Hydra 主密钥）继续只读。
    compose["services"]["core"]["volumes"]
        .as_array_mut()
        .context("core volumes 不是列表")?
        .push(json!(
            "${WONTON_INSTALL_DIR}/entry:${WONTON_INSTALL_DIR}/entry"
        ));
    compose["services"]["core"]["volumes"]
        .as_array_mut()
        .context("core volumes 不是列表")?
        .push(json!(
            "${WONTON_INSTALL_DIR}/entry-input:${WONTON_INSTALL_DIR}/entry-input:ro"
        ));
    compose["services"]["core"]["volumes"]
        .as_array_mut()
        .context("core volumes 不是列表")?
        .push(json!(
            "${WONTON_INSTALL_DIR}/secrets/tuwunel:${WONTON_INSTALL_DIR}/secrets/tuwunel"
        ));
    // 网络和核心在这几张网络上的绑定不看设置：启动时就能定下 8484 绑在哪、主网关排除哪个地址；
    // 容器和入口配置由核心按有没有要服务的名字和已发布的证书管（`entry_containers`）。
    compose["services"]["core"]["networks"]["clients"] =
        json!({"aliases":["entry-gateway.wonton.internal"]});
    // 配对前端的客户端 API 直给 Tuwunel（入口的 `paired` 前端）：入口在新后端上按这个别名找它，所以 Tuwunel
    // 也要接进 clients。clients 是隔离网络，Tuwunel 仍然连不到宿主。
    compose["services"]["tuwunel"]["networks"]["clients"] =
        json!({"aliases":["tuwunel.wonton.internal"]});
    compose["services"]["core"]["environment"]["WONTON_ENTRY_LISTEN"] =
        json!("entry-gateway.wonton.internal:8484");
    // 隧道只绑核心在 core 网络上的地址（ADR-0021）：被攻破的入口容器在 clients 网络上发到隧道端口的包
    // 落不到套接字。绑的是别名，由 Docker 的内嵌 DNS 在启动时解析；发布的 UDP 端口经 Docker DNAT 落在
    // core 网络的端点上（tests/docker_tunnel_bind.rs 断言），局域网和公网来的包照样到得了。
    compose["services"]["core"]["networks"]["core"]["aliases"]
        .as_array_mut()
        .context("core 网络的 aliases 不是列表")?
        .push(json!("tunnel.wonton.internal"));
    compose["services"]["core"]["environment"]["WONTON_TUNNEL_BIND"] =
        json!("tunnel.wonton.internal");
    // 客户端网关不能在入口接口上接受连接，防止已攻破入口读取首次配对码。
    compose["services"]["core"]["environment"]["WONTON_EXCLUDE_LISTEN"] =
        json!("entry-gateway.wonton.internal");
    compose["networks"]["clients"] = json!({"internal":true,"driver_opts":{
        "com.docker.network.bridge.gateway_mode_ipv4":"isolated",
        "com.docker.network.bridge.gateway_mode_ipv6":"isolated"
    }});
    // 连接器用固定地址：入口认对端在连接层，那里只认 IP（见 `entry_haproxy`）。
    compose["networks"]["edge"] = json!({"internal":true,
    "ipam":{"config":[{"subnet":crate::entry_haproxy::EDGE_SUBNET}]},
    "driver_opts":{
        "com.docker.network.bridge.gateway_mode_ipv4":"isolated",
        "com.docker.network.bridge.gateway_mode_ipv6":"isolated"
    }});
    // 连接器只经这张普通桥接出网。
    compose["networks"]["relay"] = json!({});
    let Some(settings) = settings else {
        // 没有入口：联邦流直接落到 Tuwunel 的 8448（私用名有自签的 TLS；有名字没入口时它只有明文，
        // 对端会停在 TLS 握手，配好入口重新安装才换成入口的 8449）。
        compose["services"]["core"]["environment"]["WONTON_MATRIX_FEDERATION_ADDR"] =
            json!("tuwunel.wonton.internal:8448");
        return Ok(serde_json::to_string_pretty(&compose)?);
    };
    // 配了解析器时核心和 lego 都用它：入口的 ACME 目录、acme-dns 和 CAA 都靠这些名字。
    let resolvers = crate::entry_settings::resolver_ips(&settings.acme_resolvers)?;
    if !resolvers.is_empty() {
        // Docker 的 127.0.0.11 在前：容器名、插件别名只有它认识；它认不出的名字转发给配置的解析器。
        // 反过来先问真实解析器时，它们在区外名字上回 NXDOMAIN，glibc 不再回退，内部名就解析不到。
        let mut servers = vec!["127.0.0.11".to_owned()];
        servers.extend(resolvers);
        compose["services"]["core"]["dns"] = json!(servers);
    }
    compose["services"]["core"]["environment"]["WONTON_MATRIX_FEDERATION_ADDR"] =
        json!("entry.wonton.internal:8449");
    Ok(serde_json::to_string_pretty(&compose)?)
}
