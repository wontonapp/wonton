//! 失败日志的完整性：一次性的初始化失败时，错误里带整段日志，不是最后几十行。

use super::*;

/// 一次性的初始化失败时，错误里带它的整段日志（几百行），不是最后几十行：真正的原因常在开头。
#[tokio::test]
async fn a_failed_install_carries_the_whole_log_not_just_the_last_lines() {
    let (docker, engine) = FakeDocker::start().await;
    let dir = tempfile::tempdir().unwrap();
    let init = container_name("app-test", "init");
    docker.set_output(
        &init,
        1,
        "",
        &(1..=150)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    docker.set_state(&init, exited(1));
    let mut m = manager_with(engine, &dir);
    m.cfg.install_timeout = Duration::ZERO;
    let error = m
        .install(&with_init(""), &[], super::langs())
        .await
        .unwrap_err();
    let message = error.to_string();
    assert!(message.contains("line 1\n"), "{message}");
    assert!(message.contains("line 150"), "{message}");
}
