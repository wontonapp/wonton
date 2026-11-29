//! 令牌每次都用 userinfo 校验且不缓存；长度和空白按原样算。

use super::*;

#[tokio::test]
async fn token_is_always_checked_with_userinfo_and_never_cached() {
    let http = FakeHttp::new(vec![
        response(200, r#"{"sub":"@bob:home.example"}"#),
        response(401, "secret-error"),
    ]);
    let verifier = verifier(FakeDns::public(), http.clone(), Arc::new(Clock::default()));
    let mut input = token("home.example:8448");
    assert_eq!(verifier.verify(&input).await.unwrap(), "@bob:home.example");
    input.expires_in = u64::MAX;
    assert_eq!(
        verifier.verify(&input).await,
        Err(ShareIdentityFailure::InvalidToken)
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 2);
    input.expires_in = 0;
    assert_eq!(
        verifier.verify(&input).await,
        Err(ShareIdentityFailure::InvalidToken)
    );
    input.expires_in = 1;
    input.access_token = SecretString::new("");
    assert_eq!(
        verifier.verify(&input).await,
        Err(ShareIdentityFailure::InvalidToken)
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn token_length_bound_is_exact_and_opaque_whitespace_is_not_rewritten() {
    let http = FakeHttp::new(vec![response(401, ""), response(401, "")]);
    let verifier = verifier(FakeDns::public(), http.clone(), Arc::new(Clock::default()));
    let mut input = token("home.example:8448");
    input.access_token = SecretString::new("x".repeat(MAX_TOKEN_BYTES));
    assert_eq!(
        verifier.verify(&input).await,
        Err(ShareIdentityFailure::InvalidToken)
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 1);
    input.access_token = SecretString::new("x".repeat(MAX_TOKEN_BYTES + 1));
    assert_eq!(
        verifier.verify(&input).await,
        Err(ShareIdentityFailure::InvalidToken)
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 1);
    input.access_token = SecretString::new(" ");
    assert_eq!(
        verifier.verify(&input).await,
        Err(ShareIdentityFailure::InvalidToken)
    );
    assert_eq!(http.hits.load(Ordering::SeqCst), 2);
}
