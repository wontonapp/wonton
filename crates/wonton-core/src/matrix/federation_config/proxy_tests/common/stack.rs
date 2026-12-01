use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use super::super::super::PROXY_ADDR;
use super::super::super::config_toml;
use super::super::super::tests::{Account, ClusterServer, image, register_user};
use super::HOST_NETWORK;
use super::docker::docker;
use crate::http::HttpClient;

/// 一套安装：Tuwunel 和（不用宿主网络时）自己的 Docker 网络，Drop 时删掉。
pub(crate) struct Stack {
    pub(crate) dir: std::path::PathBuf,
    network: Option<String>,
    container: String,
    pub(crate) server_name: String,
    registration_secret: String,
    pub(crate) federation_port: u16,
    proxy: String,
    /// 这台安装自己的证书材料，核心出站用它当 CA。
    pub(crate) peer_tls_dir: std::path::PathBuf,
    /// 挂进容器的材料：自己的 peer.pem/key + 双方 CA 拼成的 trust.pem（A 的核心要给 B 的 Tuwunel
    /// 出示 A CA 签的证书，B 得同时信 A、B 两个 CA）。
    bundle: std::path::PathBuf,
}

impl Stack {
    /// `wonton-core init` 先写出安装目录和本机证书材料；代理地址要等转发组件监听端口出来再写，
    /// 所以起容器拆到 [`Self::launch`]。
    pub(crate) fn prepare(dir: &Path) -> Self {
        crate::install::init(dir, None).unwrap();
        let secrets = dir.join("secrets");
        let read = |name: &str| std::fs::read_to_string(secrets.join(name)).unwrap();
        // 入站 TLS 还是 Tuwunel 自己的事（server.rs：入站半段还没接，流原样交给 Tuwunel）；核心只终结
        // 出站。所以这里保留 [global.tls] 让 Tuwunel 当 TLS 服务端；allow_invalid 保持 false，Tuwunel 必须
        // 真的用挂进来的 trust.pem 验过核心按 CONNECT 目标名签的那张证书（出站由核心当客户端）。
        let tuwenel = std::fs::read_to_string(dir.join("secrets/tuwunel/tuwunel.toml")).unwrap()
            + "\n[global.tls]\ncerts = \"/etc/wonton-peer-tls/peer.pem\"\nkey = \"/etc/wonton-peer-tls/peer.key\"\ndual_protocol = true\n";
        std::fs::write(dir.join("secrets/tuwunel/tuwunel.toml"), tuwenel).unwrap();
        let token = crate::secret::random_token();
        Self {
            dir: dir.to_owned(),
            network: (!HOST_NETWORK).then(|| format!("fedproxy-test-{token}")),
            container: format!("fedproxy-test-{token}"),
            server_name: read("matrix-server-name").trim().to_owned(),
            registration_secret: read("matrix-registration-secret").trim().to_owned(),
            proxy: String::new(),
            federation_port: 0,
            peer_tls_dir: crate::peer_tls::dir(&secrets),
            bundle: dir.join("entry-peer-tls"),
        }
    }

    /// 核心的转发组件已经在监听：把代理地址写进配置、起 Tuwunel，等它报出监听端口。
    pub(crate) fn launch(mut self, proxy_port: u16, other_trust: &Path) -> Self {
        // 自己的叶照旧；信任包拼上对方 CA（自己的 trust.pem 本来就有系统根和本机 CA）。
        std::fs::create_dir_all(&self.bundle).unwrap();
        for name in ["peer.pem", "peer.key"] {
            std::fs::copy(self.peer_tls_dir.join(name), self.bundle.join(name)).unwrap();
        }
        let mut trust = std::fs::read(self.peer_tls_dir.join("trust.pem")).unwrap();
        trust.extend(std::fs::read(other_trust.join("trust.pem")).unwrap());
        std::fs::write(self.bundle.join("trust.pem"), trust).unwrap();
        let proxy_host = if HOST_NETWORK {
            "127.0.0.1"
        } else {
            "host.docker.internal"
        };
        let config =
            std::fs::read_to_string(self.dir.join("secrets/tuwunel/wonton-fed.toml")).unwrap();
        let config = config.replace(PROXY_ADDR, &format!("{proxy_host}:{proxy_port}"));
        std::fs::write(self.dir.join("secrets/tuwunel/wonton-fed.toml"), config).unwrap();
        self.proxy = format!("{proxy_host}:{proxy_port}");
        if let Some(network) = &self.network {
            docker(&["network", "create", network]);
        }
        docker(&self.run_args());
        self.federation_port = if HOST_NETWORK {
            self.listening_port()
        } else {
            let mapped = docker(&["port", &self.container, "8448/tcp"]);
            mapped
                .lines()
                .next()
                .and_then(|line| line.rsplit(':').next())
                .and_then(|port| port.parse().ok())
                .unwrap_or_else(|| panic!("读不出映射的端口：{mapped}"))
        };
        self
    }

    /// 用宿主网络时 Tuwunel 自己挑的端口，从它的日志里读（客户端和联邦同一个端口）。
    fn listening_port(&self) -> u16 {
        // 共享主机过载时 Tuwunel 光 RocksDB open 就能近一分钟：和 wait_ready 一样放宽，别把慢当死。
        let deadline = Instant::now() + Duration::from_secs(240);
        loop {
            let logs = docker(&["logs", &self.container]);
            let port = logs.lines().rev().find_map(|line| {
                let (_, port) = line.split_once("Listening on [\"tcp:127.0.0.1:")?;
                port.split('"').next()?.parse().ok()
            });
            match port {
                Some(port) => return port,
                None if Instant::now() > deadline => {
                    panic!("Tuwunel 的日志里没有它挑上的端口：{logs}")
                }
                None => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    }

    /// 正式 compose 里 tuwunel 服务的命令和安装目录下的绑定挂载（命名卷不挂），加上 [`HOST_NETWORK`]
    /// 定的网络和端口，代理变量照 compose 置空。
    fn run_args(&self) -> Vec<String> {
        let compose: serde_json::Value = serde_saphyr::from_str(crate::install::COMPOSE).unwrap();
        let tuwunel = &compose["services"]["tuwunel"];
        let strings = |value: &serde_json::Value| -> Vec<String> {
            value
                .as_array()
                .expect("compose 里是列表")
                .iter()
                .map(|item| item.as_str().expect("compose 里是字符串").to_owned())
                .collect()
        };
        let mut args: Vec<String> = [
            "run",
            "--detach",
            "--name",
            &self.container,
            "--env",
            "SSL_CERT_FILE=/etc/wonton-peer-tls/trust.pem",
            "--env",
            "TUWUNEL_CONFIG=/etc/tuwunel/tuwunel.toml",
        ]
        .map(str::to_owned)
        .into();
        let network = match &self.network {
            Some(network) => [
                "--network",
                network,
                "--add-host",
                "host.docker.internal:host-gateway",
                "--publish",
                "127.0.0.1::8448",
            ],
            None => [
                "--network",
                "host",
                "--env",
                "TUWUNEL_ADDRESS=127.0.0.1",
                "--env",
                "TUWUNEL_PORT=0",
            ],
        };
        args.extend(network.map(str::to_owned));
        for name in ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"] {
            args.extend(["--env".to_owned(), format!("{name}=")]);
        }
        let install_dir = self.dir.to_string_lossy();
        for volume in strings(&tuwunel["volumes"]) {
            if volume.starts_with("${WONTON_INSTALL_DIR}/secrets/peer-tls:") {
                continue;
            }
            if volume.starts_with("${WONTON_INSTALL_DIR}/") {
                let mount = volume.replace("${WONTON_INSTALL_DIR}", &install_dir);
                args.extend(["--volume".to_owned(), mount]);
            }
        }
        args.extend([
            "--volume".to_owned(),
            format!("{}:/etc/wonton-peer-tls:ro", self.bundle.display()),
        ]);
        // 慢启动时失败日志里要看得出卡在哪一步；只在失败时被 CI 打出来。
        args.extend(["--env".to_owned(), "RUST_LOG=tuwunel=debug".to_owned()]);
        args.push(image());
        args.extend(strings(&tuwunel["command"]));
        args
    }

    /// 把对方放进名单并热加载（核心配对成立时做的事）。
    pub(crate) fn allow(&self, peer: &str) {
        std::fs::write(
            self.dir.join("secrets/tuwunel/wonton-fed.toml"),
            config_toml(
                &self.server_name,
                &BTreeSet::from([peer.to_owned()]),
                &BTreeSet::new(),
            )
            .replace(PROXY_ADDR, &self.proxy),
        )
        .unwrap();
        docker(&["kill", "--signal", "SIGUSR1", &self.container]);
    }

    pub(crate) fn server(&self) -> ClusterServer {
        ClusterServer {
            name: self.container.clone(),
            address: format!("http://127.0.0.1:{}", self.federation_port),
            server_name: self.server_name.clone(),
            fed_path: None,
            jwt_key: std::fs::read_to_string(self.dir.join("secrets/matrix-jwt.pem")).unwrap(),
        }
    }

    pub(crate) async fn register(&self, user: &str) -> Account {
        let address = self.server().address;
        register_user(
            &HttpClient::new(),
            &address,
            &self.registration_secret,
            user,
            false,
        )
        .await
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let logs = Command::new("docker")
                .args(["logs", "--tail", "30", &self.container])
                .output();
            if let Ok(logs) = logs {
                eprintln!(
                    "{} 的日志：\n{}{}",
                    self.container,
                    String::from_utf8_lossy(&logs.stdout),
                    String::from_utf8_lossy(&logs.stderr)
                );
            }
        }
        let _ = Command::new("docker")
            .args(["rm", "--force", "--volumes", &self.container])
            .output();
        if let Some(network) = &self.network {
            let _ = Command::new("docker")
                .args(["network", "rm", network])
                .output();
        }
    }
}
