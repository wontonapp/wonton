//! 端口先被别人占了，tusd 照样用自己挑的端口工作。

use super::*;

/// 端口已经被别人占着时照样能用：`free_port` 拿到的号码交出去之前就可能被抢走。
///
/// 先后顺序是钉住的：抢端口的监听者先起，而且收下连接就断（连接立刻被拒）；之后才起 tusd。
/// 修好以前 tusd 绑不上这个端口就退出，测试却连上了抢端口的东西，创建上传拿到 503（对方收下连接就断）。
/// 抢端口的自己也绑 0：先挑号再绑，中间会被并行的测试抢走（CI 上见过 `AddrInUse`）。
#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用它起一次性的 tusd"]
async fn an_upload_works_when_the_port_is_already_taken() {
    let thief = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let stolen = thief.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((socket, _)) = thief.accept().await {
            drop(socket);
        }
    });
    let s = setup().await;
    assert_ne!(s.tusd.port, stolen, "tusd 用的是自己挑的端口");
    let id = s.create(1).await;
    assert_eq!(
        s.call(Method::HEAD, &format!("/_wonton/files/uploads/{id}"))
            .await
            .offset(),
        0
    );
}
