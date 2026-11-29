//! 核心注入的变量：哪些引用算、哪些不算，以及各自的 `spec` 下限。

use super::*;

#[test]
fn smtp_variables_require_spec_0_11_in_compose_and_inline_configs() {
    for name in ["WONTON_SMTP_HOST", "WONTON_SMTP_PORT", "WONTON_MAIL_FROM"] {
        for reference in [
            format!("${name}"),
            format!("${{{name}}}"),
            format!("${{{name}:?required}}"),
            format!("${{{name}?required}}"),
            format!("${{OTHER:-${{{name}}}}}"),
            format!("${{OTHER:+${{{name}}}}}"),
        ] {
            let manifest = json!({"permissions": ["notify"]});
            let mut doc = document("0.10", manifest, plain());
            doc["services"]["web"]["environment"] = json!({"SMTP": reference});
            assert_eq!(problems(&doc).len(), 1, "{doc}");
            doc["services"]["web"]["environment"] = json!([format!("SMTP={reference}")]);
            assert_eq!(problems(&doc).len(), 1, "{doc}");
            doc["services"]["web"]["environment"] = json!({});
            doc["services"]["web"]["configs"] = json!(["mail"]);
            doc["configs"] = json!({"mail": {"content": format!("smtp={reference}")}});
            assert_eq!(problems(&doc).len(), 1, "{doc}");
            doc["x-wonton"]["spec"] = json!("0.11");
            assert!(problems(&doc).is_empty(), "{doc}");
            doc["services"]["web"]["environment"] = json!({"SMTP": reference});
            assert!(problems(&doc).is_empty(), "{doc}");
        }
    }
}

#[test]
fn smtp_names_outside_interpolated_values_do_not_raise_the_floor() {
    let service = json!({
        "image": "nginx",
        "environment": {
            "WONTON_SMTP_HOST": "WONTON_SMTP_HOST",
            "${WONTON_SMTP_PORT}": "$${WONTON_SMTP_PORT}",
            "FROM": "$${WONTON_MAIL_FROM}",
            "OTHER": "${WONTON_SMTP_HOST_SUFFIX:-local}",
            "ERROR": "${OTHER:?use ${WONTON_MAIL_FROM}}"
        },
        "x-mail": "${WONTON_MAIL_FROM}"
    });
    let mut doc = document(
        "0.10",
        json!({"permissions": ["notify"], "description": {"en": "${WONTON_SMTP_HOST}"}}),
        service,
    );
    doc["configs"] = json!({"mail": {"file": "${WONTON_MAIL_FROM}.txt"}});
    assert!(problems(&doc).is_empty());
    for reference in [
        "${WONTON_SMTP_HOST:-smtp.example}",
        "${WONTON_SMTP_PORT-25}",
        "${WONTON_MAIL_FROM:-}",
        "${WONTON_SMTP_HOST:+enabled}",
        "${WONTON_MAIL_FROM+enabled}",
        "${WONTON_MATRIX_ALLOWED_USERS:-${WONTON_MATRIX_OWNER}}",
    ] {
        let service = json!({"image": "nginx", "environment": {"VALUE": reference}});
        let mut doc = document("0.8", json!({}), service);
        doc["configs"] = json!({"mail": {"content": reference}});
        assert!(problems(&doc).is_empty(), "{doc}");
    }
}

#[test]
fn the_gateway_cidr_and_app_host_variables_require_spec_0_14() {
    for (name, reference) in [
        ("WONTON_GATEWAY_CIDR", "TRUST: ${WONTON_GATEWAY_CIDR}"),
        ("WONTON_APP_HOST", "HOSTS: $WONTON_APP_HOST"),
    ] {
        let mut doc = document("0.13", json!({}), plain());
        doc["services"]["web"]["environment"] = json!({"VALUE": reference});
        let found = problems(&doc);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        doc["x-wonton"]["spec"] = json!("0.14");
        assert!(problems(&doc).is_empty(), "{name}");
    }
}

#[test]
fn all_new_variables_are_checked_even_after_an_unrelated_reference() {
    let service = json!({"image": "nginx", "environment": {"SMTP":
        "${OTHER} ${WONTON_SMTP_HOST}:${WONTON_SMTP_PORT} ${WONTON_MAIL_FROM} ${WONTON_SMTP_HOST}"
    }});
    assert_eq!(problems(&document("0.10", json!({}), service)).len(), 3);
}

/// `WONTON_BOT_AI_LEVEL` 是 0.15 才开始注入的变量（#615）：`spec` 写低了要在 `plugin check` 就报
/// 要升 spec，而不是装到旧核心上才在插值时报“变量没有注入”。
#[test]
fn the_bot_ai_level_variable_requires_spec_0_15() {
    let service = json!({"image": "nginx", "environment": {"LEVEL": "${WONTON_BOT_AI_LEVEL}"}});
    let found = problems(&document(
        "0.14",
        json!({"permissions": ["matrix.bot"]}),
        service.clone(),
    ));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("services.web.environment.LEVEL references WONTON_BOT_AI_LEVEL"),
        "{found:?}"
    );
    assert!(found[0].contains("spec \"0.15\""), "{found:?}");
    assert!(problems(&document("0.15", json!({}), service)).is_empty());
}

/// 每个 Bot 的变量也是 0.9 的写法：0.9 起每个 Bot 一组容器，旧核心不注入。
#[test]
fn per_bot_variables_require_spec_0_9() {
    for name in ["WONTON_BOT_NAME", "WONTON_BOT_DATA"] {
        let service = json!({"image": "nginx", "environment": {"V": format!("${{{name}}}")}});
        let mut doc = document("0.8", json!({"bots": {"services": ["web"]}}), service);
        assert_eq!(problems(&doc).len(), 1, "{name}: {doc}");
        doc["x-wonton"]["spec"] = json!("0.9");
        assert!(problems(&doc).is_empty(), "{name}: {doc}");
    }
}

#[test]
fn external_url_needs_spec_0_14() {
    let manifest = json!({"clients": {"tcp": [{"service": "web", "port": 22, "name": "ssh"}]}});
    let service = json!({"image": "nginx", "labels": {"url": "${WONTON_EXTERNAL_URL}"}});
    let found = problems(&document("0.13", manifest.clone(), service.clone()));
    assert!(
        found
            .iter()
            .any(|p| p.contains("services.web.labels.url references WONTON_EXTERNAL_URL")),
        "{found:?}"
    );
    assert!(problems(&document("0.14", manifest, service)).is_empty());
}
