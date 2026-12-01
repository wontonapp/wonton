//! 调用的期限：空闲到期算不确定并告诉插件取消，有进度就接着等，调用方取消也告诉插件。

use super::*;

/// 没有进度到期：告诉插件取消，结果算不确定，插件可能已经做了。到期的是空闲期限：只有它不同，等的时间就不同。
#[tokio::test]
async fn a_silent_tool_times_out_as_uncertain_and_the_plugin_is_told() {
    let upstreams = Upstreams::new();
    let plugin = plugin("application/json").await;
    let total = Duration::from_secs(10);
    for (told, idle) in [(1, Duration::from_millis(100)), (2, Duration::from_secs(1))] {
        let server = limited(&plugin, idle, total);
        let started = Instant::now();
        let called = upstreams
            .call(&server, "silent", NO_ARGUMENTS, std::future::pending())
            .await;
        let waited = started.elapsed();
        assert!(waited >= idle && waited < total / 2, "{waited:?}");
        let Err(CallError::Uncertain { kind, message }) = called else {
            panic!("{called:?}");
        };
        assert_eq!(kind, UncertainKind::TimedOut);
        assert!(message.contains("是否已执行不确定"), "{message}");
        within(async {
            while plugin.state.cancelled.load(Ordering::SeqCst) < told {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
    }
}

/// 有进度就接着等，直到总期限。
#[tokio::test]
async fn progress_keeps_a_call_alive_up_to_the_total_limit() {
    let upstreams = Upstreams::new();
    let plugin = plugin("application/json").await;
    // 进度每 50 毫秒一次，结果在 400 毫秒之后：比空闲期限长得多。
    let server = limited(&plugin, Duration::from_millis(200), Duration::from_secs(30));
    let called =
        within(upstreams.call(&server, "progress", NO_ARGUMENTS, std::future::pending())).await;
    assert!(called.is_ok(), "{called:?}");

    let server = limited(&plugin, Duration::from_secs(1), Duration::from_millis(300));
    let called =
        within(upstreams.call(&server, "chatty", NO_ARGUMENTS, std::future::pending())).await;
    assert!(
        matches!(
            called,
            Err(CallError::Uncertain {
                kind: UncertainKind::TimedOut,
                ..
            })
        ),
        "{called:?}"
    );
}

#[tokio::test]
async fn a_cancelled_call_tells_the_plugin() {
    let upstreams = Upstreams::new();
    let plugin = plugin("application/json").await;
    let called = upstreams
        .call(
            &plugin.server,
            "silent",
            NO_ARGUMENTS,
            tokio::time::sleep(Duration::from_millis(50)),
        )
        .await;
    assert!(matches!(called, Err(CallError::Cancelled)), "{called:?}");
    assert_eq!(plugin.state.cancelled.load(Ordering::SeqCst), 1);
}
