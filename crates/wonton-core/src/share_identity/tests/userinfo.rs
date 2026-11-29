//! userinfo 的重定向和不可信错误体都不外泄。

use super::*;

#[tokio::test]
async fn userinfo_redirects_and_untrusted_error_bodies_never_escape() {
    for (status, body, expected) in [
        (
            302,
            "opaque-secret-for-one-call",
            ShareIdentityFailure::UserInfoFailed,
        ),
        (
            500,
            "opaque-secret-for-one-call",
            ShareIdentityFailure::UserInfoFailed,
        ),
        (
            403,
            "opaque-secret-for-one-call",
            ShareIdentityFailure::InvalidToken,
        ),
        (
            200,
            r#"{"sub":"@bob:evil.example"}"#,
            ShareIdentityFailure::ServerNameMismatch,
        ),
        (
            200,
            "not-json opaque-secret-for-one-call",
            ShareIdentityFailure::UserInfoFailed,
        ),
    ] {
        let http = FakeHttp::new(vec![response(status, body)]);
        let verifier = verifier(FakeDns::public(), http.clone(), Arc::new(Clock::default()));
        let input = token("home.example:8448");
        let failure = verifier.verify(&input).await.unwrap_err();
        assert_eq!(failure, expected);
        assert!(!format!("{failure:?} {input:?}").contains(input.access_token.expose()));
        assert_eq!(http.hits.load(Ordering::SeqCst), 1);
    }
}
