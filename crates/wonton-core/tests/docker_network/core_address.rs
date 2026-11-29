//! 核心在插件网络上占最后一个地址：并发分配时不占自动地址，容器重建后也不变。

use super::*;

/// 并发分配显式小网段，自动地址不能占用核心保留的最后一个地址。
#[tokio::test]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn plugin_networks_created_at_the_same_time_all_keep_the_core_address_free() {
    let mut names = test_docker::Names::new();
    let pool = private_pool("concurrent", &mut names).await;
    let engine = Engine::connect()
        .unwrap()
        .with_network_pool(pool, Detector::Here);
    engine.check_server().await.unwrap();
    test_docker::ensure_image(&engine, &image()).await;
    let labels = HashMap::new();
    let networks: Vec<String> = (0..20)
        .map(|i| names.oneshot_network(&format!("concurrent-{i}")))
        .collect();
    let core = names.oneshot_container("concurrent-core");
    let own = names.oneshot_network("concurrent-own");
    let created = join_all(
        networks
            .iter()
            .map(|name| engine.create_network(name, &labels, NetworkReach::Isolated)),
    )
    .await;
    for result in created {
        result.unwrap();
    }
    // none 模式的容器不能再接入别的网络（Docker 29 实测），核心容器先放在自己的一次性网络上。
    engine
        .create_network(&own, &labels, NetworkReach::Egress)
        .await
        .unwrap();
    sleeper(&engine, &core, &own).await;
    let mut subnets = Vec::new();
    for name in &networks {
        let subnet = subnet_of(name).await;
        assert_eq!(subnet.prefix_len(), 26);
        assert!(pool.subnet().contains(&subnet));
        for other in &subnets {
            assert!(!overlaps(subnet, *other));
        }
        subnets.push(subnet);
        assert_core_attach(&engine, name, &core, subnet).await;
        engine.disconnect_network(name, &core).await.unwrap();
    }
}

#[tokio::test]
#[ignore = "需要 Docker，用 --include-ignored 运行"]
async fn containers_get_the_lower_half_and_the_core_keeps_its_address_across_recreation() {
    let mut names = test_docker::Names::new();
    let pool = private_pool("recreation", &mut names).await;
    let engine = Engine::connect()
        .unwrap()
        .with_network_pool(pool, Detector::Here);
    test_docker::ensure_image(&engine, &image()).await;
    for reach in [
        NetworkReach::Egress,
        NetworkReach::Internal,
        NetworkReach::Isolated,
    ] {
        let kind = format!("{reach:?}").to_lowercase();
        let network = names.oneshot_network(&format!("recreation-{kind}"));
        let app = names.oneshot_container(&format!("recreation-app-{kind}"));
        let core = names.oneshot_container(&format!("recreation-core-{kind}"));
        engine
            .create_network(&network, &HashMap::new(), reach)
            .await
            .unwrap();
        sleeper(&engine, &app, &network).await;
        let address = engine.core_address(&network).await.unwrap();
        let attach = Endpoint {
            address: Some(address.to_string()),
            ..Default::default()
        };
        // 核心容器删掉重建后还是这个地址。每个容器停下要等 10 秒，只在一种网络上重建。
        let cycles = if reach == NetworkReach::Egress { 2 } else { 1 };
        for _ in 0..cycles {
            let other = names.oneshot_network(&format!("recreation-core-net-{kind}"));
            engine.remove_container(&core).await.unwrap();
            engine.remove_network(&other).await.unwrap();
            engine
                .create_network(&other, &HashMap::new(), NetworkReach::Egress)
                .await
                .unwrap();
            sleeper(&engine, &core, &other).await;
            engine
                .connect_network_at(&network, &core, attach.clone())
                .await
                .unwrap();
            let got = engine.endpoint_address(&core, &network).await.unwrap();
            assert_eq!(got.as_deref(), Some(address.to_string().as_str()));
            engine.remove_container(&core).await.unwrap();
            engine.remove_network(&other).await.unwrap();
        }
        let got = engine
            .endpoint_address(&app, &network)
            .await
            .unwrap()
            .unwrap();
        let ip: std::net::Ipv4Addr = got.parse().unwrap();
        let subnet = inspect(&network).await.ipam.unwrap().config.unwrap()[0]
            .subnet
            .clone()
            .unwrap();
        let subnet: ipnet::Ipv4Net = subnet.parse().unwrap();
        let lower: ipnet::Ipv4Net = subnet
            .subnets(subnet.prefix_len() + 1)
            .unwrap()
            .next()
            .unwrap();
        assert!(lower.contains(&ip), "{ip} 不在前一半 {lower}");
        assert_eq!(last_usable(subnet), Some(address));
    }
}
