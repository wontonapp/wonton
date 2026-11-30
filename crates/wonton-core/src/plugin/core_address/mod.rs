//! 每个插件网络的最后一个可用地址留给核心（ADR-0023 的“只信任核心的地址”）。用请求头认用户的应用，信任的代理地址
//! 只写这个地址（`WONTON_CORE_ADDRESS`）：地址要固定，核心容器重建后还是它，不能为此重建插件。
//!
//! Engine 28 不许在自动分配的网段上指定地址，`AuxiliaryAddresses` 预留的地址谁都分配不了（都实测）。
//! 核心从自己的地址池挑 /26，显式 IPAM 的 `IPRange` 只给前一半，容器自动分配占不到后一半。

mod address;
mod attach;
mod create;
mod endpoint;
mod reservation;

pub(super) use self::address::egress_address;
pub use self::address::{CIDR_VAR, PLACEHOLDER, VAR, last_usable};
pub(crate) use self::address::{Layout, layout_of};
pub use self::endpoint::Endpoint;
pub(in crate::plugin) use self::reservation::Reservation;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ipnet::Ipv4Net;

    use super::super::docker::NetworkReach;
    use super::super::fake_docker::FakeDocker;
    use super::address::{last_usable, lower_half};
    use super::reservation::{CREATE_ATTEMPTS, subnet_taken};

    const OVERLAP: &str = "cannot create network a (br-a): conflicts with network b (br-b): \
                           networks have overlapping IPv4";

    #[tokio::test]
    async fn a_subnet_taken_again_and_again_is_retried_until_the_network_keeps_the_core_address() {
        let (docker, engine) = FakeDocker::start().await;
        docker.reject_pinned_networks(3, OVERLAP);
        engine
            .create_network("n", &HashMap::new(), NetworkReach::Isolated)
            .await
            .unwrap();
        engine.core_address("n").await.unwrap();
    }

    #[tokio::test]
    async fn a_subnet_that_stays_taken_is_reported_as_a_docker_rejection() {
        let (docker, engine) = FakeDocker::start().await;
        docker.reject_pinned_networks(CREATE_ATTEMPTS, OVERLAP);
        let error = engine
            .create_network("n", &HashMap::new(), NetworkReach::Isolated)
            .await
            .unwrap_err();
        assert!(subnet_taken(&error), "{error}");
        assert!(docker.networks().is_empty());
    }

    #[tokio::test]
    async fn only_a_taken_subnet_is_retried() {
        let (docker, engine) = FakeDocker::start().await;
        docker.reject_pinned_networks(1, "permission denied");
        let error = engine
            .create_network("n", &HashMap::new(), NetworkReach::Isolated)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("permission denied"), "{error}");
        assert!(docker.networks().is_empty());
        assert_eq!(docker.writes(), ["POST /networks/create"]);
    }

    fn net(text: &str) -> Ipv4Net {
        text.parse().unwrap()
    }

    #[test]
    fn the_core_gets_the_last_usable_address_and_containers_the_lower_half() {
        let cases = [
            ("172.18.0.0/16", "172.18.255.254", "172.18.0.0/17"),
            ("192.168.32.0/20", "192.168.47.254", "192.168.32.0/21"),
            ("10.1.2.0/24", "10.1.2.254", "10.1.2.0/25"),
            ("10.213.0.64/26", "10.213.0.126", "10.213.0.64/27"),
        ];
        for (subnet, core, lower) in cases {
            assert_eq!(last_usable(net(subnet)).unwrap().to_string(), core);
            assert_eq!(lower_half(net(subnet)).unwrap().to_string(), lower);
        }
        assert_eq!(last_usable(net("10.0.0.0/31")), None);
    }
}
