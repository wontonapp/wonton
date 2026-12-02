//! 起 Tuwunel 容器的准备：挂配置、挑镜像、读它挑上的端口。

use testcontainers::{ContainerAsync, GenericImage, TestcontainersError};

/// 本地开发环境的配置和镜像，测试用同一份。
const COMPOSE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../deploy/dev/matrix/compose.yaml"
));
pub(super) const CONFIG: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../deploy/dev/matrix/tuwunel.toml"
));
pub(super) const CONFIG_PATH: &str = "/etc/tuwunel/tuwunel.toml";
pub(super) const PORT: u16 = 8008;

/// `WONTON_TEST_LOG` 有值时打开日志（值是 tracing 的过滤规则），写到标准错误；失败的时候按时间顺序留下当时发生了什么。
pub(super) fn init_test_logging() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let filter = std::env::var("WONTON_TEST_LOG").unwrap_or_else(|_| "info".to_owned());
        let filter = tracing_subscriber::EnvFilter::try_new(filter)
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn"));
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .with_writer(std::io::stderr)
            .try_init()
            .ok();
    });
}

/// 起不来时把 Docker 的原始报错连同本机需要的东西一起抛出去。
pub(super) fn start_failed(error: &TestcontainersError) -> ! {
    panic!(
        "启动 Tuwunel 容器失败：{error}。测试需要 Docker；testcontainers 不读 docker context，\
         套接字不在 /var/run/docker.sock 时先运行 \
         export DOCKER_HOST=\"$(docker context inspect --format '{{{{.Endpoints.docker.Host}}}}')\""
    )
}

/// Tuwunel 挑上的端口：它把 `Listening on ["tcp:127.0.0.1:端口"]` 打在 stdout 上，绑好了才打。
pub(super) async fn listening_port(container: &ContainerAsync<GenericImage>) -> u16 {
    let stdout = container
        .stdout_to_vec()
        .await
        .expect("读 Tuwunel 的 stdout");
    let text = String::from_utf8_lossy(&stdout);
    text.lines()
        .rev()
        .find_map(|line| {
            let (_, port) = line.split_once("Listening on [\"tcp:127.0.0.1:")?;
            port.split('"').next()?.parse().ok()
        })
        .unwrap_or_else(|| panic!("Tuwunel 的日志里没有它挑上的端口：{text}"))
}

/// compose.yaml 里的镜像，拆成名字和标签；CI 经 `WONTON_TEST_IMAGES` 指到镜像仓库副本
/// （wonton-test-images），本地按 compose 里的上游引用拉。摘要先去掉再拆：testcontainers 只收标签。
pub(super) fn image() -> (String, String) {
    let (name, tag) = COMPOSE
        .lines()
        .find_map(|line| line.trim().strip_prefix("image: "))
        .and_then(|image| {
            image
                .split_once('@')
                .map_or(image, |(r, _)| r)
                .rsplit_once(':')
        })
        .expect("compose.yaml 里应有带标签的 Tuwunel 镜像");
    let mapped = wonton_test_images::image(&format!("{name}:{tag}"));
    mapped
        .rsplit_once(':')
        .map(|(name, tag)| (name.to_owned(), tag.to_owned()))
        .expect("镜像引用应有标签")
}
