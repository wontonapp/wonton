//! 推送服务出错时怎么回报 Tuwunel：暂时性错误让它重试，明确拒绝不重试。

use super::common::*;

#[tokio::test]
async fn a_struggling_push_service_makes_tuwunel_retry_and_a_refusal_does_not() {
    let home = Home::start().await;
    let notice = notification(&home.pushkey);

    home.service.answer(StatusCode::SERVICE_UNAVAILABLE);
    assert!(matches!(
        home.push.notify(&notice).await,
        Err(PushError::Unavailable(_))
    ));
    home.service.answer(StatusCode::TOO_MANY_REQUESTS);
    assert!(matches!(
        home.push.notify(&notice).await,
        Err(PushError::Unavailable(_))
    ));
    // 推送服务拒绝了这条（比如太大）：重试也没用，不让 Tuwunel 重发，订阅留着。
    home.service.answer(StatusCode::PAYLOAD_TOO_LARGE);
    assert!(home.push.notify(&notice).await.unwrap().is_empty());
    assert!(home.push.registration(&home.device).is_some());

    // 推送服务整个连不上：0 号端口上不会有人监听，连接立刻失败。先绑后关的随机端口可能被别的程序占去。
    let endpoint = "http://127.0.0.1:0/up";
    let subscription = Subscription::new(endpoint, UA_PUBLIC, AUTH).unwrap();
    home.push.register(home.device, subscription).unwrap();
    assert!(matches!(
        home.push.notify(&notice).await,
        Err(PushError::Unavailable(_))
    ));
}
