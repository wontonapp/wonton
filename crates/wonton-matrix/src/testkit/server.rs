//! `TestServer` 的方法：起容器或连现成的服务器，签发令牌登录，以及冻住、注册账号这些管理操作。

use std::{path::PathBuf, time::Duration};

use crate::{MatrixSession, Result, SessionConfig, StoreConfig};
use testcontainers::{
    GenericImage, ImageExt, TestcontainersError,
    core::{Host, IntoContainerPort, WaitFor},
    runners::AsyncRunner,
};

use super::{
    Admin, Issuer, PushGateway, TestServer, admin,
    container::{
        CONFIG, CONFIG_PATH, PORT, image, init_test_logging, listening_port, start_failed,
    },
    random::random_hex,
};

impl TestServer {
    /// 默认用 Docker 起一台一次性的 Tuwunel。
    ///
    /// 设置了 `WONTON_MATRIX_HOMESERVER` 时改连现成的服务器（例如 dev.sh 起的服务器，或经隧道的
    /// 本地代理），用 `WONTON_MATRIX_JWT_KEY` 指向的私钥签发，默认是 dev.sh 生成的密钥。
    pub async fn start() -> Self {
        init_test_logging();
        let Ok(url) = std::env::var("WONTON_MATRIX_HOMESERVER") else {
            return Self::container(&[]).await;
        };
        let key_path = std::env::var("WONTON_MATRIX_JWT_KEY")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../deploy/dev/matrix/.secrets/jwt-ed25519.pem")
            });
        let pem = std::fs::read(&key_path)
            .unwrap_or_else(|error| panic!("读取签发私钥 {}：{error}", key_path.display()));
        Self {
            url,
            issuer: Issuer::from_private_key_pem(&pem),
            registration_secret: None,
            _container: None,
        }
    }

    /// 用 Docker 起一台一次性的 Tuwunel，`overrides` 以环境变量形式覆盖配置。
    pub async fn container(overrides: &[(&str, &str)]) -> Self {
        Self::start_container(overrides, false)
            .await
            .unwrap_or_else(|error| start_failed(&error))
    }

    /// 能把推送发到 `gateway`（测试进程里扮演推送代理的推送网关）的 Tuwunel：经只代理推送代理域名的出站代理，
    /// 和产品里一样。
    ///
    /// 容器要连回测试进程。Linux 上宿主的防火墙（比如 ufw）常常挡住容器到宿主的连接，回环地址不受影响，所以这台
    /// Tuwunel 用宿主的网络、只听回环地址；Docker Desktop、OrbStack 上容器经 `host.docker.internal` 到宿主。
    pub async fn with_push_gateway(gateway: &PushGateway) -> Self {
        let proxy = gateway.tuwunel_proxy();
        if !cfg!(target_os = "linux") {
            return Self::container(&[("TUWUNEL_PROXY", proxy.as_str())]).await;
        }
        // 端口交给 Tuwunel 自己挑（`TUWUNEL_PORT=0`）：先挑再交出去，到它真绑之间隔着几百毫秒，宿主上别的进程
        // （出站连接也从这段临时端口里取）能把它抢走，Tuwunel 就绑不上。
        let overrides = [
            ("TUWUNEL_PROXY", proxy.as_str()),
            ("TUWUNEL_ADDRESS", "127.0.0.1"),
            ("TUWUNEL_PORT", "0"),
        ];
        Self::start_container(&overrides, true)
            .await
            .unwrap_or_else(|error| start_failed(&error))
    }

    /// `host_network` 为真时容器用宿主的网络，端口由 Tuwunel 自己挑、从它的日志里读；否则容器在自己的网络里，
    /// 听 8008，宿主经容器的地址连（Docker Desktop 这类到不了容器地址的平台才发布到宿主端口）。
    async fn start_container(
        overrides: &[(&str, &str)],
        host_network: bool,
    ) -> std::result::Result<Self, TestcontainersError> {
        let issuer = Issuer::generate();
        let secret = random_hex(32);
        let (name, tag) = image();
        let image = GenericImage::new(name, tag)
            .with_wait_for(WaitFor::message_on_either_std("Listening on"));
        // 走 Docker 的网络时，只在宿主到不了容器地址的平台（Docker Desktop、OrbStack）才发布到宿主端口。
        let image = match host_network {
            true => image,
            false if cfg!(target_os = "linux") => image,
            false => image.with_exposed_port(PORT.tcp()),
        };
        let mut request = image
            .with_copy_to(CONFIG_PATH, CONFIG.as_bytes().to_vec())
            .with_env_var("TUWUNEL_CONFIG", CONFIG_PATH)
            .with_env_var("TUWUNEL_JWT__KEY", issuer.public_key_pem())
            .with_env_var("TUWUNEL_REGISTRATION_SHARED_SECRET", &secret)
            // 这个标签登记是哪个测试进程起的：testcontainers 起的名字是随机的，本机多套测试并行时
            // 认不出是谁的容器。
            .with_label("wonton.test-pid", std::process::id().to_string())
            // 容器起步预算，不是测试断言的超时：共用的测试机 IO 忙时 Tuwunel 起步会超过
            // testcontainers 的默认 60 秒，到点容器被强杀、删除还慢，整条测试跟着挂。
            .with_startup_timeout(Duration::from_secs(180));
        request = match host_network {
            true => request.with_network("host"),
            // Docker Desktop、OrbStack 自带这个名字，Linux 上要显式加。
            false => request.with_host("host.docker.internal", Host::HostGateway),
        };
        for (key, value) in overrides {
            request = request.with_env_var(*key, *value);
        }
        let container = request.start().await?;
        let url = match host_network {
            true => format!("http://127.0.0.1:{}", listening_port(&container).await),
            // 测试进程在 Docker 的宿主上，直接走容器的地址：不发布宿主端口，就没有 Docker 挑中的那个号被宿主上
            // 别的套接字占掉这回事——临时端口段里一直在发生，配上就是 `address already in use`。
            false if cfg!(target_os = "linux") => {
                let ip = container.get_bridge_ip_address().await.expect("容器地址");
                format!("http://{ip}:{PORT}")
            }
            false => {
                let host = container.get_host().await.expect("容器地址");
                let port = container.get_host_port_ipv4(PORT).await.expect("容器端口");
                format!("http://{host}:{port}")
            }
        };
        Ok(Self {
            url,
            issuer,
            registration_secret: Some(secret),
            _container: Some(container),
        })
    }

    pub fn config(&self, device_name: &str, store: StoreConfig) -> SessionConfig {
        SessionConfig {
            homeserver_url: self.url.clone(),
            device_name: device_name.to_owned(),
            store,
            proxy: None,
        }
    }

    /// 客户端用核心签发的 JWT 登录。
    pub async fn try_login(&self, jwt: &str) -> Result<MatrixSession> {
        MatrixSession::login_with_jwt(&self.config("测试设备", StoreConfig::InMemory), jwt).await
    }

    /// 核心为 `localpart` 签发登录令牌，客户端用它登录一台新设备。
    pub async fn login(&self, localpart: &str, device_name: &str) -> MatrixSession {
        self.login_with_store(localpart, device_name, StoreConfig::InMemory)
            .await
    }

    pub async fn login_with_store(
        &self,
        localpart: &str,
        device_name: &str,
        store: StoreConfig,
    ) -> MatrixSession {
        self.login_via(&self.url, localpart, device_name, store)
            .await
    }

    /// 经 `homeserver_url`（比如 [`Relay`](super::Relay) 的地址）登录，之后的请求都走它。
    pub async fn login_via(
        &self,
        homeserver_url: &str,
        localpart: &str,
        device_name: &str,
        store: StoreConfig,
    ) -> MatrixSession {
        let config = SessionConfig {
            homeserver_url: homeserver_url.to_owned(),
            ..self.config(device_name, store)
        };
        let jwt = self.issuer.login_token(localpart);
        MatrixSession::login_with_jwt(&config, &jwt)
            .await
            .unwrap_or_else(|error| panic!("{localpart} 登录失败：{error}"))
    }

    /// 冻住服务器：连接还能建立，但请求永远等不到回应，相当于隧道断开时请求挂住。只有测试自己起的容器能冻。
    pub async fn freeze(&self) {
        self._container
            .as_ref()
            .expect("现成的服务器不能冻住")
            .pause()
            .await
            .expect("冻住 Tuwunel 容器");
    }

    /// 注册一个用密码登录的账号（用现成 Matrix 账号登录的测试用），返回完整用户 ID 和密码。容器要开着密码登录
    /// （`TUWUNEL_LOGIN_WITH_PASSWORD=true`），只有测试自己起的容器能注册。
    pub async fn register_password_user(&self, localpart: &str) -> (String, String) {
        let secret = self
            .registration_secret
            .as_deref()
            .expect("现成的服务器没有注册密钥");
        let password = random_hex(16);
        let response = admin::register_user(
            &matrix_sdk::reqwest::Client::new(),
            &self.url,
            secret,
            localpart,
            &password,
            false,
        )
        .await;
        let user_id = response["user_id"]
            .as_str()
            .expect("注册接口应返回用户 ID")
            .to_owned();
        (user_id, password)
    }

    /// 核心的管理账号，只有测试自己起的容器才有。
    pub async fn admin(&self) -> Admin {
        let secret = self
            .registration_secret
            .as_deref()
            .expect("现成的服务器没有管理密钥");
        Admin::register(&self.url, secret).await
    }
}
