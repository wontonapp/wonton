//! 头信任（Cloudflare）模式：来源只取头，直连入口的一律被拒。

use crate::entry_haproxy::Trust;

use super::common::{Chain, From, SUFFIX};

#[test]
#[ignore = "需要 Docker，起入口、连接器和后端验证头模式"]
fn header_trust_takes_the_source_from_the_header_only_through_the_connector() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let chain = runtime.block_on(Chain::start(
        Trust::Header("CF-Connecting-IP".to_owned()),
        None,
    ));
    let name = format!("immich.{SUFFIX}");
    let _ = chain.client4a.clone();
    // 经连接器来的请求，来源取头里的地址；没带就留在客户端自己身上。直连入口的一律被拒。
    let (status, _, body, error) = chain.request(
        &name,
        From::A,
        &chain.connector4,
        &["-H", "CF-Connecting-IP: 198.51.100.7"],
    );
    assert_eq!(status, 200, "{error}");
    assert!(body.contains("real=198.51.100.7"), "{body}");
    let (status, _, body, error) = chain.request(&name, From::A, &chain.connector4, &[]);
    assert_eq!(status, 200, "{error}");
    // 没带来源头时不读 PROXY，来源留在连接器上。
    assert!(
        body.contains(&format!("real={}", chain.connector4)),
        "{body}"
    );
    let entry4 = chain.entry4.clone();
    let (status, _, _, _) = chain.request(&name, From::A, &entry4, &[]);
    assert_eq!(status, 0);
}
