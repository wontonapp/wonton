use std::process::Command;

use aws_lc_rs::encoding::AsDer;
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use super::client::wait_ready;
use super::config::{config_server_name, docker_run_args, image};
use crate::config::MatrixConfig;
use crate::http::HttpClient;
use crate::matrix::Matrix;

/// 一台测试用的 Tuwunel：容器名、映射出来的地址、挂进去的名单文件。
pub(crate) struct ClusterServer {
    pub(crate) name: String,
    pub(crate) address: String,
    pub(crate) server_name: String,
    pub(crate) fed_path: Option<std::path::PathBuf>,
    /// 核心管理账号登 JWT 用的私钥。
    pub(crate) jwt_key: String,
}

/// 一组测试容器和它们的专用网络，Drop 时全部删掉。
pub(crate) struct Cluster {
    network: String,
    pub(crate) servers: Vec<ClusterServer>,
}

impl Cluster {
    /// `files` 按顺序起容器；`Some(fed 名字)` 的那台按两份配置启动（-c 两次）。
    /// 先持有 `Cluster` 再逐台加：中途失败（包括 panic）Drop 会删掉已经起的容器。
    pub(crate) async fn start(dir: &tempfile::TempDir, files: &[(&str, Option<&str>)]) -> Self {
        let network = format!("fedcfg-test-{}", crate::secret::random_token());
        let created = Command::new("docker")
            .args(["network", "create", &network])
            .output()
            .expect("运行 Docker");
        assert!(
            created.status.success(),
            "建测试网络：{}",
            String::from_utf8_lossy(&created.stderr)
        );
        let mut cluster = Self {
            network,
            servers: Vec::new(),
        };
        for (index, (file, fed)) in files.iter().enumerate() {
            let server = Self::start_server(dir, &cluster.network, index, file, *fed).await;
            cluster.servers.push(server);
        }
        cluster
    }
    /// 起一台测试服务器：生成自签证书、按两份配置（可选）挂载、映射端口、等就绪。
    async fn start_server(
        dir: &tempfile::TempDir,
        network: &str,
        index: usize,
        file: &str,
        fed: Option<&str>,
    ) -> ClusterServer {
        let name = format!("fedcfg-test-{index}-{}", crate::secret::random_token());
        // 别名就是服务器名：没有它，embedded DNS 解析不了对端名（hosts 只挂在本机那台）。
        let server_name = config_server_name(dir, file);
        // 配置里 [global.tls] 指向的证书：和正式安装一样是自签的（ADR-0050）。
        let tls =
            rcgen::generate_simple_self_signed(vec![server_name.clone()]).expect("生成自签证书");
        std::fs::write(dir.path().join(format!("{index}.crt")), tls.cert.pem()).unwrap();
        std::fs::write(
            dir.path().join(format!("{index}.key")),
            tls.signing_key.serialize_pem(),
        )
        .unwrap();
        // 核心的管理账号用 JWT 登录，Tuwunel 要知道对应的公钥。
        let pair = Ed25519KeyPair::generate().unwrap();
        let jwt_key = format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            STANDARD.encode(pair.to_pkcs8().unwrap().as_ref())
        );
        let jwt_public = STANDARD.encode(pair.public_key().as_der().unwrap().as_ref());
        let mut docker_args = docker_run_args(dir, network, index, &name, &server_name, file);
        docker_args.push("--env".to_owned());
        docker_args.push(format!(
            "TUWUNEL_JWT__KEY=-----BEGIN PUBLIC KEY-----\n{jwt_public}\n-----END PUBLIC KEY-----\n"
        ));
        // 镜像名后面的都是 tuwunel 自己的命令行。
        let mut command_args = vec!["-c".to_owned(), "/etc/tuwunel/tuwunel.toml".to_owned()];
        let fed_path = match fed {
            Some(fed) => {
                let path = dir.path().join(fed);
                let mount = format!("{}:/etc/tuwunel/wonton-fed.toml:ro", path.display());
                docker_args.push("--volume".to_owned());
                docker_args.push(mount);
                command_args.push("-c".to_owned());
                command_args.push("/etc/tuwunel/wonton-fed.toml".to_owned());
                Some(path)
            }
            None => None,
        };
        docker_args.push(image());
        docker_args.extend(command_args);
        let output = Command::new("docker")
            .args(&docker_args)
            .output()
            .expect("运行 Docker");
        assert!(
            output.status.success(),
            "启动 Tuwunel：{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mapped = Command::new("docker")
            .args(["port", &name, "8448/tcp"])
            .output()
            .unwrap();
        let logs = Command::new("docker")
            .args(["logs", "--tail", "5", &name])
            .output()
            .map(|logs| {
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&logs.stdout),
                    String::from_utf8_lossy(&logs.stderr)
                )
            })
            .unwrap_or_default();
        assert!(mapped.status.success(), "读取 Tuwunel 端口失败：{logs}");
        let address = format!(
            "http://{}",
            String::from_utf8(mapped.stdout).unwrap().trim()
        );
        let server = ClusterServer {
            name,
            address,
            server_name,
            fed_path,
            jwt_key,
        };
        wait_ready(&server.address).await;
        server
    }

    /// 连编号 `index` 的核心侧配置（客户端接口走映射到宿主回环的端口）。
    pub(crate) fn matrix_config(&self, index: usize, registration_secret: &str) -> MatrixConfig {
        MatrixConfig {
            url: self.servers[index].address.clone(),
            server_name: self.servers[index].server_name.clone(),
            jwt_key: self.servers[index].jwt_key.clone(),
            registration_secret: registration_secret.to_owned(),
        }
    }

    /// 经管理房间命令热加载：走产品里同一个 `Matrix::connect`，核心的管理账号自己加入后发命令。
    pub(crate) async fn reload(&self, index: usize, registration_secret: &str) {
        let state = tempfile::tempdir().unwrap();
        let matrix = Matrix::connect(
            &self.matrix_config(index, registration_secret),
            state.path(),
            HttpClient::new(),
        )
        .await
        .expect("核心连上 Tuwunel");
        matrix.reload_config().await.expect("热加载命令被接受");
    }
}

impl Drop for Cluster {
    fn drop(&mut self) {
        for server in &self.servers {
            let _ = Command::new("docker")
                .args(["rm", "--force", "--volumes", &server.name])
                .output();
        }
        let _ = Command::new("docker")
            .args(["network", "rm", &self.network])
            .output();
    }
}
