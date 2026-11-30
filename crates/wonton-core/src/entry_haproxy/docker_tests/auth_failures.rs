//! 认证失败按来源计数：超过上限才封，IPv6 按 /64 合并算。

use crate::entry_haproxy::Trust;

use super::common::{Chain, From, SUFFIX};

#[test]
#[ignore = "需要 Docker，起入口、连接器和后端验证限速"]
fn auth_failures_are_counted_per_source_and_masked_to_slash_64() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let chain = runtime.block_on(Chain::start(Trust::ProxyV2, None));
    let name = format!("immich.{SUFFIX}");
    let failing = ["-H", "x-fail: 1"];
    let connector4 = chain.connector4.clone();
    let connector4b = chain.connector4b.clone();
    let connector6 = chain.connector6.clone();
    let connector6b = chain.connector6b.clone();
    // 计数超过 10 才封（和 0021-verification 的“6 次、第 7 个 429”同一套计数）：前 11 次失败照常回 200。
    for _ in 0..11 {
        let (status, headers, _, error) = chain.request(&name, From::A, &connector4, &failing);
        assert_eq!(status, 200, "{error}");
        assert!(!headers.contains("x-wonton-auth-failure"), "{headers}");
    }
    let (status, _, _, _) = chain.request(&name, From::A, &connector4, &failing);
    assert_eq!(status, 429);
    // 另一个 IPv4 来源是另一个桶。
    let (status, _, _, _) = chain.request(&name, From::B, &connector4b, &[]);
    assert_eq!(status, 200);

    // IPv6 按 /64：两个来源合起来算，超过 10 次之后两个来源都 429。
    for _ in 0..7 {
        let (status, _, _, error) = chain.request(&name, From::A, &connector6, &failing);
        assert_eq!(status, 200, "{error}");
    }
    for _ in 0..4 {
        let (status, _, _, error) = chain.request(&name, From::B, &connector6b, &failing);
        assert_eq!(status, 200, "{error}");
    }
    let (status, _, _, _) = chain.request(&name, From::B, &connector6b, &[]);
    assert_eq!(status, 429);
    let (status, _, _, _) = chain.request(&name, From::A, &connector6, &[]);
    assert_eq!(status, 429);
}
