//! 会话只在连续超时后换掉：同时超时算一次，长调用和长读还在跑就不算卡死，换掉时结束上面的调用。

use super::*;

#[tokio::test]
async fn a_session_that_keeps_timing_out_is_replaced() {
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let mut upstreams = connected(&plugin).await;
    plugin.stuck_lists.store(3, Ordering::SeqCst);
    for _ in 0..3 {
        assert!(upstreams.tools(server).await.is_err());
    }
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 1);
    upstreams.set_tools_timeout(Duration::from_secs(5));
    assert!(upstreams.tools(server).await.is_ok());
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 2);
}

/// 只是偶尔慢：中间拿到过回答，就不算连续。
#[tokio::test]
async fn an_answer_between_timeouts_keeps_the_session() {
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let mut upstreams = connected(&plugin).await;
    for _ in 0..3 {
        plugin.stuck_lists.store(2, Ordering::SeqCst);
        assert!(upstreams.tools(server).await.is_err());
        assert!(upstreams.tools(server).await.is_err());
        upstreams.set_tools_timeout(Duration::from_secs(5));
        assert!(upstreams.tools(server).await.is_ok());
        upstreams.set_tools_timeout(Duration::from_millis(50));
    }
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 1);
}

/// 几个 Agent 在同一次慢的时候一起超时，算一次。
#[tokio::test]
async fn timeouts_at_the_same_moment_count_once() {
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let mut upstreams = connected(&plugin).await;
    plugin.stuck_lists.store(4, Ordering::SeqCst);
    let (a, b, c, d) = tokio::join!(
        upstreams.tools(server),
        upstreams.tools(server),
        upstreams.tools(server),
        upstreams.tools(server),
    );
    assert!(a.is_err() && b.is_err() && c.is_err() && d.is_err());
    upstreams.set_tools_timeout(Duration::from_secs(5));
    assert!(upstreams.tools(server).await.is_ok());
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 1);
}

/// 串行的服务器做长调用时 `tools/list` 排在后面：这不是卡死，会话和调用都要留着。
#[tokio::test]
async fn a_long_call_keeps_the_session_while_lists_time_out() {
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let upstreams = connected(&plugin).await;
    plugin.stuck_lists.store(4, Ordering::SeqCst);
    let call = upstreams.call(server, "progress", NO_ARGUMENTS, std::future::pending());
    let lists = async {
        tokio::task::yield_now().await;
        for _ in 0..4 {
            assert!(upstreams.tools(server).await.is_err());
        }
    };
    let (call, ()) = within(async { tokio::join!(call, lists) }).await;
    assert!(call.is_ok(), "{call:?}");
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 1);
}

/// 长时间的读也一样：有状态的子进程不能因为它排在后面的 `tools/list` 被丢掉。
#[tokio::test]
async fn a_long_read_keeps_the_session_while_lists_time_out() {
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let upstreams = connected(&plugin).await;
    plugin.stuck_lists.store(3, Ordering::SeqCst);
    let read = upstreams.read_resource(server, "x://held", 64);
    let lists = async {
        tokio::task::yield_now().await;
        for _ in 0..3 {
            assert!(upstreams.tools(server).await.is_err());
        }
        plugin.state.held_reads.notify_one();
    };
    let (read, ()) = within(async { tokio::join!(read, lists) }).await;
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(plugin.initializes.load(Ordering::SeqCst), 1);
}

/// 换掉会话时，上面还在跑的调用结束，原因写明，不混进插件的错误。
#[tokio::test]
async fn replacing_a_session_ends_what_was_running_on_it() {
    let plugin = plugin("application/json").await;
    let server = &plugin.server;
    let upstreams = connected(&plugin).await;
    plugin.stuck_lists.store(3, Ordering::SeqCst);
    for _ in 0..2 {
        assert!(upstreams.tools(server).await.is_err());
    }
    // 这个调用比第三次列工具晚开始，解释不了它的超时。
    let (listed, called) = tokio::join!(upstreams.tools(server), async {
        tokio::time::sleep(Duration::from_millis(10)).await;
        within(upstreams.call(server, "silent", NO_ARGUMENTS, std::future::pending())).await
    });
    assert!(listed.is_err());
    let Err(CallError::Uncertain { kind, message }) = called else {
        panic!("{called:?}");
    };
    assert_eq!(kind, UncertainKind::SessionReplaced);
    assert!(message.contains("已被换掉"), "{message}");
}
