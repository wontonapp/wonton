//! 各行为子模块共用的夹具：镜像、一次性资源名、私网地址段占位、容器与网段的检查。

use super::*;

/// busybox：本地从 ECR Public 拉；CI 经 `WONTON_TEST_IMAGES` 指到镜像仓库副本（wonton-test-images）。
pub(crate) fn image() -> String {
    wonton_test_images::image("public.ecr.aws/docker/library/busybox:1.37")
}

/// 候选次序对进程和测试固定；占位网络用最后一个 /26 把整个 /16 真正占住。
pub(crate) fn candidate_octets(start: u8) -> impl Iterator<Item = u8> {
    (0u16..256)
        .map(move |offset| start.wrapping_add(offset as u8))
        .filter(|&octet| octet != 213)
}

#[derive(Debug)]
pub(crate) struct PrivatePoolClaim {
    pub(crate) pool: NetworkPool,
    pub(crate) network: String,
}

pub(crate) fn docker_subnet_taken(error: &BollardError) -> bool {
    let message = match error {
        BollardError::DockerResponseServerError { message, .. }
        | BollardError::DockerStreamError { error: message } => message,
        _ => return false,
    };
    message.contains("overlap") || message.contains("already in use")
}

pub(crate) fn placeholder_request(name: String, subnet: Ipv4Net) -> NetworkCreateRequest {
    NetworkCreateRequest {
        name,
        internal: Some(true),
        ipam: Some(Ipam {
            config: Some(vec![IpamConfig {
                subnet: Some(subnet.to_string()),
                ..Default::default()
            }]),
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub(crate) async fn occupied_subnets() -> Vec<Ipv4Net> {
    let mut occupied: Vec<Ipv4Net> = docker()
        .list_networks(None)
        .await
        .unwrap()
        .into_iter()
        .filter_map(|network| network.ipam)
        .flat_map(|ipam| ipam.config.unwrap_or_default())
        .filter_map(|config| config.subnet?.parse().ok())
        .collect();
    let routes = std::fs::read_to_string("/proc/net/route").unwrap();
    for line in routes.lines().skip(1) {
        let fields: Vec<_> = line.split_whitespace().collect();
        let destination = u32::from_str_radix(fields[1], 16).unwrap();
        let mask = u32::from_str_radix(fields[7], 16).unwrap();
        if mask != 0 {
            let address = std::net::Ipv4Addr::from(destination.to_le_bytes());
            occupied.push(
                Ipv4Net::new(address, mask.count_ones() as u8)
                    .unwrap()
                    .trunc(),
            );
        }
    }
    occupied
}

pub(crate) async fn claim_private_pool(
    names: &mut test_docker::Names,
    candidates: impl IntoIterator<Item = u8>,
) -> PrivatePoolClaim {
    let occupied = occupied_subnets().await;
    claim_private_pool_from(names, candidates, &occupied).await
}

pub(crate) async fn claim_private_pool_from(
    names: &mut test_docker::Names,
    candidates: impl IntoIterator<Item = u8>,
    occupied: &[Ipv4Net],
) -> PrivatePoolClaim {
    let mut tried = Vec::new();
    for octet in candidates.into_iter().take(16) {
        let pool: NetworkPool = format!("10.{octet}.0.0/16").parse().unwrap();
        let subnet = pool.subnet();
        if occupied.iter().any(|used| overlaps(subnet, *used)) {
            tried.push(subnet);
            continue;
        }
        let network = names.oneshot_network(&format!("private-pool-{octet}"));
        let claim = subnet.subnets(26).unwrap().last().unwrap();
        match docker()
            .create_network(placeholder_request(network.clone(), claim))
            .await
        {
            Ok(_) => return PrivatePoolClaim { pool, network },
            Err(error) if docker_subnet_taken(&error) => tried.push(subnet),
            Err(error) => panic!("创建测试专用 /16 {subnet} 的占位网络 {network} 失败：{error}"),
        }
    }
    let count = tried.len();
    let listed = tried
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("、");
    panic!("{count} 个候选 /16 都被占了：{listed}");
}

pub(crate) async fn private_pool(test: &str, names: &mut test_docker::Names) -> NetworkPool {
    use std::sync::LazyLock;
    static SEED: LazyLock<u32> = LazyLock::new(|| getrandom::u32().unwrap());
    let seed = *SEED ^ std::process::id();
    let start = test
        .bytes()
        .fold(seed, |n, b| n.wrapping_mul(31) ^ u32::from(b)) as u8;
    claim_private_pool(names, candidate_octets(start))
        .await
        .pool
}

pub(crate) fn free_candidate_octets(start: u8, occupied: &[Ipv4Net], limit: usize) -> Vec<u8> {
    candidate_octets(start)
        .filter(|&octet| {
            let subnet: Ipv4Net = format!("10.{octet}.0.0/16").parse().unwrap();
            occupied.iter().all(|used| !overlaps(subnet, *used))
        })
        .take(limit)
        .collect()
}

pub(crate) fn candidate_start(text: &str) -> u8 {
    text.bytes()
        .fold(0x9e37_79b9u32, |n, b| n.wrapping_mul(31) ^ u32::from(b)) as u8
}

pub(crate) fn docker() -> bollard::Docker {
    bollard::Docker::connect_with_defaults().unwrap()
}

pub(crate) async fn inspect(name: &str) -> NetworkInspect {
    docker().inspect_network(name, None).await.unwrap()
}

/// 一直运行的小容器，接在 `network` 上。
pub(crate) async fn sleeper(engine: &Engine, name: &str, network: &str) {
    let body = ContainerCreateBody {
        image: Some(image()),
        cmd: Some(vec!["sleep".to_owned(), "3600".to_owned()]),
        host_config: Some(HostConfig {
            network_mode: Some(network.to_owned()),
            ..Default::default()
        }),
        ..Default::default()
    };
    engine.create_container(name, body).await.unwrap();
    engine.start_container(name).await.unwrap();
}

pub(crate) fn overlaps(left: Ipv4Net, right: Ipv4Net) -> bool {
    left.contains(&right.network()) || right.contains(&left.network())
}

pub(crate) async fn subnet_of(name: &str) -> Ipv4Net {
    inspect(name).await.ipam.unwrap().config.unwrap()[0]
        .subnet
        .as_ref()
        .unwrap()
        .parse()
        .unwrap()
}

pub(crate) async fn assert_core_attach(
    engine: &Engine,
    network: &str,
    core: &str,
    subnet: Ipv4Net,
) {
    let address = engine.core_address(network).await.unwrap();
    assert_eq!(last_usable(subnet), Some(address));
    engine
        .connect_network_at(
            network,
            core,
            Endpoint {
                address: Some(address.to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let got = engine.endpoint_address(core, network).await.unwrap();
    assert_eq!(got.as_deref(), Some(address.to_string().as_str()));
}
