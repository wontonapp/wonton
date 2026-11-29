//! 核心自挑 /26：被占的段跳过，一个 /16 装得下远超 Docker 默认地址池的网络数（#120）。

use super::*;

/// 第一个 /26 从创建到断言完成一直被占用，核心必须跳过它，不能靠测试释放网段。
#[tokio::test]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn a_network_already_on_the_next_subnet_is_skipped() {
    let mut names = test_docker::Names::new();
    let pool = private_pool("occupied", &mut names).await;
    let engine = Engine::connect()
        .unwrap()
        .with_network_pool(pool, Detector::Here);
    test_docker::ensure_image(&engine, &image()).await;
    let taken = names.oneshot_network("occupied-taken");
    let plugin = names.oneshot_network("occupied-plugin");
    let core = names.oneshot_container("occupied-core");
    let own = names.oneshot_network("occupied-own");
    let first = pool.subnet().subnets(26).unwrap().next().unwrap();
    docker()
        .create_network(NetworkCreateRequest {
            name: taken.clone(),
            internal: Some(true),
            ipam: Some(Ipam {
                config: Some(vec![IpamConfig {
                    subnet: Some(first.to_string()),
                    ..Default::default()
                }]),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await
        .unwrap();
    engine
        .create_network(&plugin, &HashMap::new(), NetworkReach::Internal)
        .await
        .unwrap();
    let chosen = subnet_of(&plugin).await;
    assert_eq!(chosen.prefix_len(), 26);
    assert!(pool.subnet().contains(&chosen));
    assert!(!overlaps(chosen, first));
    assert_eq!(subnet_of(&taken).await, first);
    // none 模式的容器不能再接入别的网络（Docker 29 实测），核心容器先放在自己的一次性网络上。
    engine
        .create_network(&own, &HashMap::new(), NetworkReach::Egress)
        .await
        .unwrap();
    sleeper(&engine, &core, &own).await;
    assert_core_attach(&engine, &plugin, &core, chosen).await;
}

/// 40 个插件网络全部落在配置的地址段里、互不重叠。Docker 默认地址池大约建 30 个网络就用完（#120），
/// 旧做法（让 Docker 分网段）装到第 30 个左右就失败；核心自挑 /26 后一个 /16 够 1024 个。
#[tokio::test]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn forty_plugin_networks_all_fit_the_configured_pool() {
    let mut names = test_docker::Names::new();
    let pool = private_pool("forty", &mut names).await;
    let engine = Engine::connect()
        .unwrap()
        .with_network_pool(pool, Detector::Here);
    let networks: Vec<String> = (0..40)
        .map(|i| names.oneshot_network(&format!("forty-{i}")))
        .collect();
    for name in &networks {
        engine
            .create_network(name, &HashMap::new(), NetworkReach::Internal)
            .await
            .unwrap();
    }
    let mut subnets = Vec::new();
    for name in &networks {
        let subnet = subnet_of(name).await;
        assert_eq!(subnet.prefix_len(), 26, "{name}");
        assert!(
            pool.subnet().contains(&subnet),
            "{name}: {subnet} 不在地址段里"
        );
        subnets.push(subnet);
    }
    for (i, left) in subnets.iter().enumerate() {
        for right in &subnets[i + 1..] {
            assert!(!overlaps(*left, *right), "{left} 和 {right} 重叠");
        }
    }
}
