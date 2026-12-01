//! 结果和读取的大小上限：超了按请求报错，带上限和读到的量，共享连接和并发请求不受影响。

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_huge_resource_is_stopped_while_reading_and_reported_as_too_large() {
    for content_type in ["application/json", "text/event-stream"] {
        let upstreams = Upstreams::with_limits(1 << 20, Duration::from_secs(5));
        let plugin = plugin(content_type).await;
        let read = upstreams.read_resource(&plugin.server, "x://big", 1 << 20);
        let result = tokio::time::timeout(Duration::from_secs(30), read)
            .await
            .expect("上限要在读响应体时生效");
        assert!(
            matches!(result, Err(ReadError::TooLarge)),
            "{content_type}: {result:?}"
        );
    }
}

/// 超过上限的结果，失败说明里带上限和至少读到了多少：Agent 才知道插件做到了哪一步、结果有多大。
#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_result_reports_the_limit_and_the_bytes_read() {
    for content_type in ["application/json", "text/event-stream"] {
        let upstreams = Upstreams::with_limits(1 << 20, Duration::from_secs(5));
        let plugin = plugin(content_type).await;
        let server = &plugin.server;
        let error = upstreams
            .call(server, "big", NO_ARGUMENTS, std::future::pending())
            .await
            .expect_err("超过上限要报出来");
        let CallError::Uncertain { kind, message } = error else {
            panic!("{content_type}: 应该是结果不确定：{error:?}");
        };
        assert_eq!(kind, UncertainKind::ResultTooLarge, "{message}");
        assert!(
            message.contains("上限 1.0 MiB"),
            "{content_type}: {message}"
        );
        // 读到超过上限才停（传输层按收到的字节数记，块的大小看连接分片），所以总有一条“至少读了”。
        assert!(message.contains("至少读了"), "{content_type}: {message}");
        plugin.stop().await;
    }
}

/// 插件声明的大小超过上限时，一个字节没读也说清声明了多少，不算成读到了多少。
#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_declares_too_much_is_reported_before_reading() {
    let upstreams = Upstreams::with_limits(1 << 20, Duration::from_secs(5));
    let server = server_at(declared_plugin().await);
    let error = upstreams
        .call(&server, "declared", NO_ARGUMENTS, std::future::pending())
        .await
        .expect_err("超过上限要报出来");
    let CallError::Uncertain { kind, message } = error else {
        panic!("应该是结果不确定：{error:?}");
    };
    assert_eq!(kind, UncertainKind::ResultTooLarge, "{message}");
    assert!(message.contains("上限 1.0 MiB"), "{message}");
    assert!(message.contains("插件声明有 100.0 MiB"), "{message}");
    assert!(!message.contains("读了"), "{message}");
}

/// 核心和 Bot 共用一个客户端：超限只算在超限的那个请求头上，另一个照常拿到结果。
#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_response_is_charged_to_its_own_request_only() {
    for content_type in ["application/json", "text/event-stream"] {
        let upstreams = Upstreams::with_limits(1 << 20, Duration::from_secs(5));
        let plugin = plugin(content_type).await;
        let server = &plugin.server;
        for round in 0..10 {
            let (slow, big) = tokio::join!(
                upstreams.call(server, "slow", NO_ARGUMENTS, std::future::pending()),
                upstreams.read_resource(server, "x://big", 1 << 20),
            );
            assert!(slow.is_ok(), "{content_type} 第 {round} 轮：{slow:?}");
            assert!(
                matches!(big, Err(ReadError::TooLarge)),
                "{content_type} 第 {round} 轮：{big:?}"
            );

            let (big, slow) = tokio::join!(
                upstreams.call(server, "big", NO_ARGUMENTS, std::future::pending()),
                upstreams.read_resource(server, "x://slow", 64),
            );
            assert!(big.is_err(), "{content_type} 第 {round} 轮");
            assert!(slow.is_ok(), "{content_type} 第 {round} 轮：{slow:?}");
        }
        assert_eq!(
            plugin.initializes.load(Ordering::SeqCst),
            1,
            "{content_type}"
        );
    }
}
