use iroh::SecretKey;

use super::fixtures::identity;

/// 回连地址能从身份里拼出来。
#[test]
fn identity_builds_an_endpoint_addr() {
    let id = SecretKey::generate().public();
    let addr = identity().endpoint_addr(id);
    assert_eq!(addr.id, id);
    assert_eq!(
        addr.relay_urls().cloned().collect::<Vec<_>>(),
        ["https://relay.example.com/".parse().unwrap()]
    );
    assert!(
        addr.ip_addrs()
            .any(|a| a == &"192.168.1.20:18482".parse().unwrap())
    );
}
