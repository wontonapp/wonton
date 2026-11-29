//! Hydra 的跳转必须继续同一个客户端和步骤，来源、协议、端口、路径都要对上。

use super::super::*;

#[test]
fn hydra_redirects_must_continue_the_expected_client_and_step() {
    let origin = "https://auth.wonton.example:8443";
    let valid = format!("{origin}/oauth2/auth?client_id=app.game&consent_verifier=secret");
    assert_eq!(
        continuation(origin, &valid, "app.game", Step::Consent).unwrap(),
        "secret"
    );
    for target in [
        valid.replace("auth.wonton.example", "attacker.example"),
        valid.replace(":8443", ":8444"),
        valid.replace("https:", "http:"),
        valid.replace("app.game", "app.other"),
        valid.replace("consent_verifier", "login_verifier"),
        format!("{valid}#fragment"),
        valid.replace("https://", "https://user@"),
        valid.replace("/oauth2/auth?", "/oauth2/token?"),
    ] {
        assert!(
            continuation(origin, &target, "app.game", Step::Consent).is_err(),
            "{target}"
        );
    }
}
