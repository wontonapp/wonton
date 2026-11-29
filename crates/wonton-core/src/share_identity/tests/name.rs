//! 服务器名只认身份本身：不是后缀也不是委派；IDNA 和 IPv6 归一化，端口写法收紧。

use super::*;

#[test]
fn exact_identity_not_suffix_or_delegate() {
    let identity = MatrixServerName::parse("HOME.EXAMPLE:08448").unwrap();
    for subject in ["@bob:home.example", "@bob:HOME.EXAMPLE:8448"] {
        assert_eq!(checked_subject(subject, &identity).unwrap(), subject);
    }
    for subject in [
        "@bob:evilhome.example",
        "@bob:home.example.evil",
        "@bob:delegated.example",
        "@bob:home.example:443",
    ] {
        assert_eq!(
            checked_subject(subject, &identity),
            Err(ShareIdentityFailure::ServerNameMismatch)
        );
    }
    assert_eq!(
        checked_subject("not-a-user-id", &identity),
        Err(ShareIdentityFailure::UserInfoFailed)
    );
}

#[test]
fn server_names_normalize_idna_ipv6_and_ports_without_url_syntax() {
    let idna = MatrixServerName::parse("BÜCHER.example").unwrap();
    assert_eq!(idna.authority(), "xn--bcher-kva.example");
    assert!(idna.same_identity(&MatrixServerName::parse("xn--bcher-kva.example:8448").unwrap()));
    let ipv6 = MatrixServerName::parse("[2001:4860:0000::8888]:08448").unwrap();
    assert_eq!(ipv6.authority(), "[2001:4860::8888]:8448");
    assert!(ipv6.same_identity(&MatrixServerName::parse("[2001:4860::8888]").unwrap()));
    for name in [
        "",
        "https://home.example",
        "user@home.example",
        "home.example/path",
        "home.example?x",
        "home.example#x",
        "home.example:0",
        "home.example:65536",
        "home.example:",
        "home.example:+443",
        "home.example:000443",
        "home.example:443:8448",
        "[::1",
        "2001:4860::1",
        "home%2eexample",
        "home.example\\evil",
        ".example",
        "home..example",
        "-bad.example",
        "home.example ",
    ] {
        assert!(MatrixServerName::parse(name).is_err(), "{name}");
    }
}
