//! `/proc/net/tcp` 的本地地址解析：IPv4、IPv6 和通配地址。

#[test]
fn proc_addresses_parse_ipv4_ipv6_and_wildcards() {
    let parse = super::super::host_relay::parse_proc_ip;
    assert_eq!(parse("0100007F").unwrap().to_string(), "127.0.0.1");
    assert_eq!(parse("00000000").unwrap().to_string(), "0.0.0.0");
    assert_eq!(
        parse("00000000000000000000000001000000")
            .unwrap()
            .to_string(),
        "::1"
    );
    assert_eq!(
        parse("00000000000000000000000000000000")
            .unwrap()
            .to_string(),
        "::"
    );
    assert_eq!(
        parse("0000000000000000FFFF00000100007F")
            .unwrap()
            .to_string(),
        "127.0.0.1"
    );
    assert!(parse("123").is_none());
}
