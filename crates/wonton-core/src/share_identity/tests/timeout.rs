//! 整个校验有准确到纳秒的截止时间。

use super::*;

struct DelayedHttp(Duration);
impl Exchange for DelayedHttp {
    fn get(
        &self,
        _: ExchangeRequest,
    ) -> IdentityFuture<'_, Result<HttpResponse, ShareIdentityFailure>> {
        Box::pin(async move {
            tokio::time::sleep(self.0).await;
            Ok(response(200, r#"{"sub":"@bob:home.example"}"#))
        })
    }
}

#[tokio::test(start_paused = true)]
async fn total_timeout_has_an_exact_deadline() {
    let mut instance = verifier(
        FakeDns::public(),
        FakeHttp::new(vec![]),
        Arc::new(Clock::default()),
    );
    instance.http = Arc::new(DelayedHttp(TOTAL_TIMEOUT - Duration::from_secs(1)));
    let input = token("home.example:8448");
    let operation = instance.verify(&input);
    tokio::pin!(operation);
    assert!(futures_util::poll!(&mut operation).is_pending());
    tokio::time::advance(TOTAL_TIMEOUT - Duration::from_secs(1)).await;
    assert!(operation.await.is_ok());
    let mut instance = verifier(
        FakeDns::public(),
        FakeHttp::new(vec![]),
        Arc::new(Clock::default()),
    );
    instance.http = Arc::new(DelayedHttp(TOTAL_TIMEOUT + Duration::from_secs(1)));
    let operation = instance.verify(&input);
    tokio::pin!(operation);
    assert!(futures_util::poll!(&mut operation).is_pending());
    tokio::time::advance(TOTAL_TIMEOUT - Duration::from_nanos(1)).await;
    assert!(futures_util::poll!(&mut operation).is_pending());
    tokio::time::advance(Duration::from_nanos(1)).await;
    assert_eq!(operation.await, Err(ShareIdentityFailure::UserInfoFailed));
}
