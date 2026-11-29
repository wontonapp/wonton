//! 环境里的运维系统和 frpc、生产 compose 模板。

#[test]
fn config_from_env_parses_operator_system_identity() {
    use std::collections::BTreeMap;
    let dir = tempfile::tempdir().unwrap();
    let token = dir.path().join("system-token");
    std::fs::write(&token, "sys\n").unwrap();
    let pdns_key = dir.path().join("pdns-key");
    std::fs::write(&pdns_key, "pdns\n").unwrap();
    let metrics = dir.path().join("metrics-password");
    std::fs::write(&metrics, "metrics\n").unwrap();
    let values: BTreeMap<&str, String> = [
        ("WONTON_HOME_ZONE", "homes.test".to_owned()),
        (
            "WONTON_HOME_STATE",
            dir.path().join("state.json").to_str().unwrap().to_owned(),
        ),
        ("WONTON_HOME_RELAY_IP", "203.0.113.10".to_owned()),
        ("WONTON_HOME_RELAY_HOST", "relay.homes.test".to_owned()),
        ("WONTON_HOME_RELAY_PORT", "443".to_owned()),
        (
            "WONTON_HOME_RELAY_SERVER_NAME",
            "relay.homes.test".to_owned(),
        ),
        (
            "WONTON_HOME_ACME_URL",
            "https://names.homes.test/acme".to_owned(),
        ),
        (
            "WONTON_HOME_ACME_INTERNAL_URL",
            "http://127.0.0.1:8054".to_owned(),
        ),
        ("WONTON_HOME_PDNS_URL", "http://127.0.0.1:8084".to_owned()),
        (
            "WONTON_HOME_PDNS_KEY_FILE",
            pdns_key.to_str().unwrap().to_owned(),
        ),
        ("WONTON_HOME_CAA_ISSUER", "letsencrypt.org".to_owned()),
        (
            "WONTON_HOME_FRPS_METRICS_URL",
            "http://127.0.0.1:7500/metrics".to_owned(),
        ),
        ("WONTON_HOME_FRPS_METRICS_USER", "wonton".to_owned()),
        (
            "WONTON_HOME_FRPS_METRICS_PASSWORD_FILE",
            metrics.to_str().unwrap().to_owned(),
        ),
        (
            "WONTON_HOME_SYSTEM_TOKEN_FILE",
            token.to_str().unwrap().to_owned(),
        ),
        (
            "WONTON_HOME_SYSTEM_DOMAINS",
            "push.homes.test,site.example".to_owned(),
        ),
    ]
    .into_iter()
    .collect();
    let config = crate::config::Config::from_lookup(|key| values.get(key).cloned()).unwrap();
    let system = config.system.expect("system identity parsed");
    assert_eq!(system.domains, ["push.homes.test", "site.example"]);
    assert!(crate::store::matches("sys", &system.token_hash));
}

#[test]
fn system_frpc_template_names_are_bare_valid_labels() {
    let text = include_str!("../../../../deploy/prod/entry-cloud/templates/system-frpc.toml.tmpl");
    let names: Vec<&str> = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("name = \""))
        .map(|name| name.trim_end_matches('"'))
        .collect();
    assert_eq!(names.len(), 9, "{names:?}");
    assert!(names.contains(&"relay-http"), "{names:?}");
    for name in names {
        assert!(crate::config::valid_label(name), "{name}");
    }
}

#[test]
fn production_compose_carries_acme_url_caa_and_metrics_password_file() {
    let text = include_str!("../../../../deploy/prod/entry-cloud/compose.yaml");
    assert!(text.contains("WONTON_HOME_CAA_ISSUER: letsencrypt.org"));
    assert!(text.contains("WONTON_HOME_ACME_URL: https://${WONTON_NAMES_HOST}/acme"));
    assert!(
        text.contains("WONTON_HOME_FRPS_METRICS_PASSWORD_FILE: /secrets/frps-metrics-password")
    );
    assert!(
        text.contains("WONTON_HOME_SYSTEM_DOMAINS: ${WONTON_HOME_SYSTEM_DOMAINS:?set in .env}")
    );
}
