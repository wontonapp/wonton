//! 测试网络和地址：从实例名派生子网，彼此不撞，也不撞宿主上常见网段。

use crate::plugin::names::LABEL_INSTANCE;
use crate::test_docker::Names;

use super::must_docker;

pub(crate) struct Setup {
    pub(crate) network: String,
    pub(crate) backend4: String,
    pub(crate) entry4: String,
    pub(crate) connector4: String,
    pub(crate) connector4b: String,
    pub(crate) connector6: String,
    pub(crate) connector6b: String,
    pub(crate) lan4: String,
    pub(crate) client4a: String,
    pub(crate) client4b: String,
    pub(crate) client6a: String,
    pub(crate) client6b: String,
}

/// 所有容器的 `--network` 参数：测试网络、地址和（有的）别名。
pub(crate) fn network_args(
    network: &str,
    labels: &Names,
    address: &str,
    aliases: &[&str],
) -> Vec<String> {
    let mut args = vec![
        "--network".to_owned(),
        network.to_owned(),
        "--ip".to_owned(),
        address.to_owned(),
        "--label".to_owned(),
        format!("{LABEL_INSTANCE}={}", labels.name()),
    ];
    for alias in aliases {
        args.push("--network-alias".to_owned());
        args.push((*alias).to_owned());
    }
    args
}

/// 本次运行专属的子网：从实例名派生，彼此不撞，也不撞宿主上常见网段。
pub(crate) fn subnets(name: &str) -> (String, String) {
    let hash = name.bytes().fold(0u32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte as u32)
    });
    let v4 = format!("10.{}.{}.0/24", 16 + hash % 200, (hash >> 8) & 0xff);
    let v6 = format!(
        "fd{:02x}:{:04x}:{:04x}::/64",
        (hash >> 24) & 0xff,
        ((hash >> 16) & 0xff) << 8 | (hash >> 8) & 0xff,
        hash & 0xff
    );
    (v4, v6)
}

pub(crate) fn owned(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

pub(crate) fn setup_network(names: &mut Names) -> Setup {
    let network = names.oneshot_network("entry");
    let (subnet4, subnet6) = subnets(names.name());
    let base4 = subnet4.trim_end_matches(".0/24").to_owned();
    let base6 = subnet6.trim_end_matches("::/64").to_owned();
    must_docker(&[
        "network",
        "create",
        "--label",
        &format!("{LABEL_INSTANCE}={}", names.name()),
        "--ipv6",
        "--subnet",
        &subnet4,
        "--subnet",
        &subnet6,
        &network,
    ]);
    Setup {
        network,
        backend4: format!("{base4}.10"),
        entry4: format!("{base4}.11"),
        connector4: format!("{base4}.21"),
        connector4b: format!("{base4}.22"),
        connector6: format!("{base6}::21"),
        connector6b: format!("{base6}::22"),
        lan4: format!("{base4}.23"),
        client4a: format!("{base4}.31"),
        client4b: format!("{base4}.32"),
        client6a: format!("{base6}::31"),
        client6b: format!("{base6}::32"),
    }
}
