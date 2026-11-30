//! 公开前端：只认列表里的 SNI，伪造的来源和头一律覆盖，不干净入口连不进来。

use crate::entry_haproxy::Trust;

use super::common::{Chain, From, SUFFIX, real_is};

#[test]
#[ignore = "需要 Docker，起入口、连接器和后端验证行为"]
fn entry_container_enforces_both_frontends() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let chain = runtime.block_on(Chain::start(Trust::ProxyV2, None));
    let name = format!("immich.{SUFFIX}");
    let client = chain.client4a.clone();

    // 列表里的名字照常过，客户端伪造的来源、入口和带下划线的头都被处理掉。
    let (status, _, body, error) = chain.request(
        &name,
        From::A,
        &chain.connector4,
        &[
            "-H",
            "X-Real-IP: 9.9.9.9",
            "-H",
            "X-Wonton-Entry: lan",
            "-H",
            "X-Forwarded-For: 9.9.9.9",
            "-H",
            "X_Remote_User: evil",
        ],
    );
    assert_eq!(status, 200, "{error}");
    assert!(body.contains("entry=public"), "{body}");
    assert!(real_is(&body, &client), "{body}");
    assert!(body.contains("fwd="), "{body}");
    assert!(body.trim_end().ends_with("und="), "{body}");

    // 列表外的 SNI 握手就失败。
    let (status, _, _, error) = chain.request(
        "unlisted.home.example.test",
        From::A,
        &chain.connector4,
        &[],
    );
    assert_eq!(status, 0);
    assert!(error.contains("unrecognized name"), "{error}");

    // Host 和 SNI 不一致回 421；带端口的形式放行。
    let (status, _, _, _) = chain.request(
        &name,
        From::A,
        &chain.connector4,
        &["-H", "Host: other.example.test"],
    );
    assert_eq!(status, 421);
    let host = format!("Host: {name}:8443");
    let (status, _, body, _) = chain.request(&name, From::A, &chain.connector4, &["-H", &host]);
    assert_eq!(status, 200);
    assert!(body.contains(&format!("host={name}:8443")), "{body}");

    // 不经过连接器（没有 PROXY 头）进不到 HTTP。
    let entry4 = chain.entry4.clone();
    let (status, _, _, _) = chain.request(&name, From::A, &entry4, &[]);
    assert_eq!(status, 0);
}
