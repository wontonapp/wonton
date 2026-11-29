//! 授权入口只认元数据和 code 流程的精确路径与查询。

use super::super::*;

#[test]
fn auth_surface_is_exact_and_code_only() {
    for path in [crate::oidc::DISCOVERY_PATH, "/.well-known/jwks.json"] {
        assert_eq!(
            auth_route(&Method::GET, &path.parse().unwrap()),
            Ok(AuthRoute::Metadata)
        );
        assert!(auth_route(&Method::POST, &path.parse().unwrap()).is_err());
    }
    assert!(matches!(
        auth_route(
            &Method::GET,
            &"/oauth2/auth?client_id=app.game&response_type=code"
                .parse()
                .unwrap()
        ),
        Ok(AuthRoute::Authorize { .. })
    ));
    for path in [
        "/oauth2/token",
        "/oauth2/revoke",
        "/userinfo",
        "/oauth2/introspect",
        "/oauth2/sessions/logout",
        "/admin/clients",
        "/oauth2/auth/",
        "/oauth2/fallbacks/login",
    ] {
        assert!(
            auth_route(&Method::GET, &path.parse().unwrap()).is_err(),
            "{path}"
        );
    }
    for query in [
        "",
        "client_id=",
        "client_id=app.game",
        "client_id=app.game&response_type=token",
        "client_id=app.game&response_type=id_token",
        "client_id=app.game&response_type=code&client_id=app.other",
        "client_id=app.game&response_type=code&%63lient_id=app.other",
        "client_id=app.game&response_type=code&request=x",
        "client_id=app.game&response_type=code&request_uri=x",
        "client_id=app.game&login_verifier=",
        "client_id=app.game&login_verifier=a&consent_verifier=b",
        "client_id=app.game&device_verifier=a",
    ] {
        let uri = format!("/oauth2/auth?{query}").parse().unwrap();
        assert!(auth_route(&Method::GET, &uri).is_err(), "{query}");
    }
    let uri = "/oauth2/auth?client_id=app.game&response_type=code"
        .parse()
        .unwrap();
    for method in [
        Method::POST,
        Method::PUT,
        Method::DELETE,
        Method::HEAD,
        Method::OPTIONS,
    ] {
        assert!(auth_route(&method, &uri).is_err());
    }
}
