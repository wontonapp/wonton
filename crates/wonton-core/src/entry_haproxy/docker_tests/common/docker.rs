//! 真连本机 Docker：起容器用、执行命令、等加载，以及断言来源。

use std::process::Command;
use std::time::{Duration, Instant};

use crate::plugin::docker::Engine;

/// 客户端容器用的 curl（Apache-2.0）。宿主 curl 经 PROXY 声明的来源永远是网桥地址，
/// 分不出「另一个来源」，封禁按来源隔离要两个固定地址的客户端。
pub const CURL: &str = "curlimages/curl:8.11.1@sha256:c1fe1679c34d9784c1b0d1e5f62ac0a79fca01fb6377cdd33e90473c6f9f9a69";

/// 真连本机 Docker：`Engine::for_test` 是给不碰 Docker 的测试用的桩。
pub(crate) fn connected_engine() -> Engine {
    Engine::connect().expect("基础设施失败：连不上 Docker")
}

pub(crate) fn docker(args: &[&str]) -> (bool, String) {
    let output = Command::new("docker").args(args).output().unwrap();
    let mut text = String::from_utf8_lossy(&output.stderr).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stdout));
    (output.status.success(), text)
}

pub(crate) fn must_docker(args: &[&str]) -> String {
    let (ok, text) = docker(args);
    assert!(ok, "docker {args:?} 失败：{text}");
    text
}

/// 对端可能以 IPv4 出现在 PROXY 头里，也可能被写成 IPv4 映射的 IPv6（连接器双栈监听时）。
pub(crate) fn real_is(body: &str, address: &str) -> bool {
    body.contains(&format!("real={address}")) || body.contains(&format!("real=::ffff:{address}"))
}

pub(crate) fn wait_loaded(container: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let (_, logs) = docker(&["logs", container]);
        if logs.contains("Loading success") {
            return;
        }
        assert!(Instant::now() < deadline, "{container} 没起来：{logs}");
        std::thread::sleep(Duration::from_millis(200));
    }
}
