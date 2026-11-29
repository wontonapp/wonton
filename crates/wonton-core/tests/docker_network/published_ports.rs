//! 经发布端口连进核心的连接，在核心接入、退出插件网络后仍然活着（#90）。

use super::*;

const PORT: &str = "7000/tcp";

struct Names {
    core_network: String,
    plugin_network: String,
    container: String,
}

impl Names {
    /// 插件网络 `…-egress` 排在核心网络 `…_core` 前面（`-` 小于 `_`），和真实的名字一样。
    fn new(names: &mut test_docker::Names) -> Self {
        Self {
            core_network: names.oneshot_network("gateway_core"),
            plugin_network: names.oneshot_network("gateway-egress"),
            container: names.oneshot_container("gateway-core"),
        }
    }
}

/// 发一行，等它原样回来。
async fn echo(stream: &mut TcpStream, line: &str) -> std::io::Result<()> {
    stream.write_all(line.as_bytes()).await?;
    let mut back = vec![0; line.len()];
    timeout(Duration::from_secs(5), stream.read_exact(&mut back))
        .await
        .map_err(|_| std::io::Error::other("5 秒内没有回显"))??;
    assert_eq!(back, line.as_bytes());
    Ok(())
}

/// 连上发布的端口，直到容器里的回显服务应答。docker-proxy 先接受连接再连容器，容器还没监听时连接随即关闭。
async fn connect(port: u16) -> TcpStream {
    for _ in 0..100 {
        if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)).await
            && echo(&mut stream, "hello\n").await.is_ok()
        {
            return stream;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("连不上发布的端口 {port}");
}

async fn published_port(engine: &Engine, container: &str) -> u16 {
    let inspect = engine.inspect_container(container).await.unwrap().unwrap();
    let ports = inspect.network_settings.unwrap().ports.unwrap();
    let binding = &ports[PORT].as_ref().unwrap()[0];
    binding.host_port.as_ref().unwrap().parse().unwrap()
}

#[tokio::test]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn leaving_an_egress_plugin_network_keeps_connections_through_published_ports() {
    let mut names = test_docker::Names::new();
    let pool = private_pool("gateway", &mut names).await;
    let names = Names::new(&mut names);
    let engine = Engine::connect()
        .unwrap()
        .with_network_pool(pool, Detector::Here);
    engine.check_server().await.unwrap();
    test_docker::ensure_image(&engine, &image()).await;
    let labels = HashMap::new();
    engine
        .create_network(&names.core_network, &labels, NetworkReach::Egress)
        .await
        .unwrap();
    engine
        .create_network(&names.plugin_network, &labels, NetworkReach::Egress)
        .await
        .unwrap();
    let binding = PortBinding {
        host_ip: Some("127.0.0.1".to_owned()),
        host_port: Some(String::new()),
    };
    let body = ContainerCreateBody {
        image: Some(image()),
        // 回显第一个连上来的连接。
        cmd: Some(
            ["nc", "-l", "-p", "7000", "-e", "cat"]
                .map(str::to_owned)
                .into(),
        ),
        exposed_ports: Some(vec![PORT.to_owned()]),
        host_config: Some(HostConfig {
            network_mode: Some(names.core_network.clone()),
            port_bindings: Some([(PORT.to_owned(), Some(vec![binding]))].into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    engine
        .create_container(&names.container, body)
        .await
        .unwrap();
    engine.start_container(&names.container).await.unwrap();

    // 装上能出网的插件：核心接入它的网络。
    engine
        .connect_network(&names.plugin_network, &names.container, Vec::new())
        .await
        .unwrap();
    let port = published_port(&engine, &names.container).await;
    let mut stream = connect(port).await;
    // 卸载它：核心退出它的网络。
    engine
        .disconnect_network(&names.plugin_network, &names.container)
        .await
        .unwrap();
    let after = echo(&mut stream, "still here\n").await;

    // 资源已经卸完，断言连接还活着；剩下的回收交给 Names 守卫。
    engine.remove_container(&names.container).await.unwrap();
    engine.remove_network(&names.plugin_network).await.unwrap();
    engine.remove_network(&names.core_network).await.unwrap();
    after.expect("核心退出插件网络后，经发布端口的连接断了");
}
