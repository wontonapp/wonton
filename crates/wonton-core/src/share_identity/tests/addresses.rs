//! 只放行公网地址：各类非公网地址和混入非公网地址的应答都拒绝。

use super::*;

#[test]
fn every_nonpublic_address_family_and_mixed_answers_are_rejected() {
    for text in [
        "0.0.0.0",
        "127.0.0.1",
        "10.0.0.1",
        "172.16.0.1",
        "192.168.1.1",
        "100.64.0.1",
        "169.254.1.1",
        "192.0.2.1",
        "224.0.0.1",
        "240.0.0.1",
        "::",
        "::1",
        "fc00::1",
        "fe80::1",
        "ff02::1",
        "2001:db8::1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "::127.0.0.1",
        "64:ff9b::7f00:1",
        "fec0::1",
        "100::1",
        "2001::1",
        "2001:2::1",
        "2001:10::1",
        "2001:20::1",
        "3fff::1",
        "4000::1",
    ] {
        let ip = text.parse().unwrap();
        assert!(public_addresses(&[ip]).is_err(), "{text}");
        assert!(
            public_addresses(&["8.8.8.8".parse().unwrap(), ip]).is_err(),
            "mixed {text}"
        );
    }
    assert!(public_addresses(&[]).is_err());
    assert!(public_addresses(&vec!["8.8.8.8".parse().unwrap(); MAX_ADDRESSES]).is_ok());
    assert!(public_addresses(&vec!["8.8.8.8".parse().unwrap(); MAX_ADDRESSES + 1]).is_err());
    for ip in [
        "8.8.8.8",
        "2001:4860:4860::8888",
        "::ffff:8.8.8.8",
        "64:ff9b::808:808",
    ] {
        assert!(public_addresses(&[ip.parse().unwrap()]).is_ok(), "{ip}");
    }
}

#[test]
fn ipv6_allocations_and_embedded_addresses_have_exact_edges() {
    for ip in [
        "1fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
        "4000::",
        "fec0::",
        "feff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
        "2001:2:ffff:ffff:ffff:ffff:ffff:ffff",
        "2001:1f:ffff:ffff:ffff:ffff:ffff:ffff",
        "2001:2f:ffff:ffff:ffff:ffff:ffff:ffff",
        "3fff:fff:ffff:ffff:ffff:ffff:ffff:ffff",
        "::ffff:192.168.255.255",
        "64:ff9b::c0a8:ffff",
    ] {
        assert!(public_addresses(&[ip.parse().unwrap()]).is_err(), "{ip}");
    }
    for ip in [
        "2000::",
        "3fff:1000::",
        "3fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
        "2001:3::",
        "2001:30::",
        "::ffff:192.169.0.0",
        "64:ff9b::c0a9:0",
    ] {
        assert!(public_addresses(&[ip.parse().unwrap()]).is_ok(), "{ip}");
    }
}
