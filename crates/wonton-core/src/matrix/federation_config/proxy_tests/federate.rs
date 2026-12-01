use std::collections::BTreeSet;
use std::sync::Arc;

use iroh::test_utils::run_relay_server;
use wonton_tunnel::federation::{OutboundErrors, PeerStatus};

use super::super::tests::{create_room, invite, join, wait_ready};
use super::{Core, Pairings, Stack, diagnose, received, send_text, until};

#[test]
#[ignore = "需要 Docker，跑一遍约一分钟"]
fn two_installs_on_one_host_federate_through_the_core_proxy() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    // 失败时 iroh 的 warn（重新绑定失败、endpoint 关闭）跟着测试输出一起打出来。
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .try_init();
    runtime.block_on(async {
        let pairings: Pairings = Arc::default();
        let (relays, _, _relay) = run_relay_server().await.unwrap();
        // 两套同时起，谁也不指定子网。先 init 出证书材料，核心的转发组件要用这台安装自己的 CA；
        // 代理地址要等转发组件监听端口出来，再由 launch 写进配置。
        let (dir_a, dir_b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let stack_a = Stack::prepare(dir_a.path());
        let stack_b = Stack::prepare(dir_b.path());
        let a = Core::start(&pairings, &relays, &stack_a.peer_tls_dir).await;
        let b = Core::start(&pairings, &relays, &stack_b.peer_tls_dir).await;
        let (a_tls, b_tls) = (stack_a.peer_tls_dir.clone(), stack_b.peer_tls_dir.clone());
        let (stack_a, stack_b) = std::thread::scope(|scope| {
            let (a_tls, b_tls) = (a_tls.clone(), b_tls.clone());
            let started_a = scope.spawn(move || stack_a.launch(a.proxy_port, &b_tls));
            let started_b = scope.spawn(move || stack_b.launch(b.proxy_port, &a_tls));
            (started_a.join().unwrap(), started_b.join().unwrap())
        });
        pairings.lock().unwrap().extend([
            (stack_a.server_name.clone(), (a.id(), a.endpoint.addr())),
            (stack_b.server_name.clone(), (b.id(), b.endpoint.addr())),
        ]);
        let _routers = [
            a.accept_from(&b, stack_a.federation_port),
            b.accept_from(&a, stack_b.federation_port),
        ];
        a.paired
            .send_replace(BTreeSet::from([stack_b.server_name.clone()]));
        b.paired
            .send_replace(BTreeSet::from([stack_a.server_name.clone()]));

        let server_a = stack_a.server();
        let server_b = stack_b.server();
        wait_ready(&server_a.address).await;
        wait_ready(&server_b.address).await;
        // 配对成立时核心做的事：重写名单、让 Tuwunel 重读配置。要等 Tuwunel 起好，启动中收到的信号不会重读配置。
        // 代理在 tuwunel.toml 里，热加载以后照样生效。
        stack_a.allow(&stack_b.server_name);
        stack_b.allow(&stack_a.server_name);
        let alice = stack_a.register("alice").await;
        let bob = stack_b.register("bob").await;

        // A → B（邀请）和 B → A（加入）都经各自的代理；第一次要先等 well-known 失败、取对方的签名密钥。
        let room = create_room(&server_a, &alice).await;
        let (on_a, on_b, alice, bob, room) = (&server_a, &server_b, &alice, &bob, room.as_str());
        let invited = until("跨机邀请和加入", || async move {
            invite(on_a, alice, room, &bob.user_id).await?;
            join(on_b, &bob.token, room).await
        })
        .await;
        invited.unwrap_or_else(|error| panic!("{error}\n{}", diagnose(&a, &b, &pairings)));
        let body = format!("你好 {}", crate::secret::random_token());
        send_text(on_a, alice, room, &body).await;
        let body = body.as_str();
        let delivered = until("B 收到 A 发的消息", || async move {
            received(on_b, bob, room, body).await
        })
        .await;
        delivered.unwrap_or_else(|error| panic!("{error}\n{}", diagnose(&a, &b, &pairings)));

        for core in [&a, &b] {
            assert_eq!(
                core.forwarder.outbound_errors(),
                OutboundErrors::default(),
                "Tuwunel 经代理的请求都应认得出、都在配对名单里"
            );
        }
        let states = a.forwarder.watch_status().borrow().clone();
        assert_eq!(
            states.get(&stack_b.server_name),
            Some(&PeerStatus::Connected),
            "{states:?}"
        );
    });
}
