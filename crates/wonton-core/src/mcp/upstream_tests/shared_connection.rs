//! 插件回错、读超时、传输断开都不拆共享连接：只丢出错的那条，下次调用重连。

use super::*;

#[tokio::test]
async fn an_error_from_the_plugin_leaves_the_shared_connection_alone() {
    let upstreams = Upstreams::new();
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let (slow, refused) = tokio::join!(
        upstreams.call(server, "slow", NO_ARGUMENTS, std::future::pending()),
        upstreams.read_resource(server, "x://refused", 64),
    );
    assert!(slow.is_ok(), "{slow:?}");
    assert!(
        matches!(refused, Err(ReadError::Upstream(_))),
        "{refused:?}"
    );
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_read_that_times_out_leaves_the_shared_connection_alone() {
    let upstreams = Upstreams::with_read_timeout(SLOW / 4);
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let (slow, timed_out) = tokio::join!(
        upstreams.call(server, "slow", NO_ARGUMENTS, std::future::pending()),
        upstreams.read_resource(server, "x://slow", 64),
    );
    assert!(slow.is_ok(), "{slow:?}");
    assert!(
        matches!(timed_out, Err(ReadError::Unreachable(_))),
        "{timed_out:?}"
    );
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_transport_failure_reads_as_unreachable_and_the_next_call_reconnects() {
    for content_type in ["application/json", "text/event-stream"] {
        let upstreams = Upstreams::new();
        let plugin = plugin(content_type).await;
        let server = &plugin.server;
        let failed = upstreams.read_resource(server, "x://cut", 64).await;
        assert!(
            matches!(failed, Err(ReadError::Unreachable(_))),
            "{content_type}: {failed:?}"
        );
        assert!(upstreams.read_resource(server, "x://ok", 64).await.is_ok());
        assert_eq!(
            plugin.initializes.load(Ordering::SeqCst),
            2,
            "{content_type}"
        );
    }
}

/// 插件在，只是这一个请求的回答不对：和内网地址回 500 一样是插件的错，连接照用，并发的请求也不受影响。
#[tokio::test]
async fn an_http_error_for_one_request_is_the_plugins_error_and_keeps_the_connection() {
    let upstreams = Upstreams::with_limits(1 << 20, Duration::from_secs(5));
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    for uri in [
        "x://null-id",
        "x://wrong-error",
        "x://wrong-result",
        "x://http500",
        "x://wordy500",
        "x://huge500",
        "x://html",
        "x://garbled",
    ] {
        let (slow, failed) = tokio::join!(
            upstreams.call(server, "slow", NO_ARGUMENTS, std::future::pending()),
            upstreams.read_resource(server, uri, 64),
        );
        assert!(slow.is_ok(), "{uri}: {slow:?}");
        let Err(ReadError::Upstream(why)) = failed else {
            panic!("{uri}: {failed:?}");
        };
        assert!(why.len() < 4 << 10, "{uri}：错误消息有 {} 字节", why.len());
    }
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 1);
}

/// 旧连接上的调用晚一点才失败，不能把别的调用刚建好的新连接也丢掉。
#[tokio::test]
async fn a_late_failure_on_the_old_connection_keeps_the_new_one() {
    let upstreams = Upstreams::new();
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    assert!(upstreams.read_resource(server, "x://ok", 64).await.is_ok());
    let late = upstreams.read_resource(server, "x://slowcut", 64);
    let reconnect = async {
        tokio::task::yield_now().await;
        let failed = upstreams.read_resource(server, "x://cut", 64).await;
        assert!(
            matches!(failed, Err(ReadError::Unreachable(_))),
            "{failed:?}"
        );
        assert!(upstreams.read_resource(server, "x://ok", 64).await.is_ok());
    };
    let (late, ()) = tokio::join!(late, reconnect);
    assert!(matches!(late, Err(ReadError::Unreachable(_))), "{late:?}");
    assert!(upstreams.read_resource(server, "x://ok", 64).await.is_ok());
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 2);
}
