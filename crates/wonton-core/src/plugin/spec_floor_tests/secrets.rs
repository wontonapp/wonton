//! `secrets` 表的字段和取值：生成编码、`input`、`show_owner`。

use super::*;

/// 按名字的表（`secrets`）里的新字段：`*` 展开成实际的键，一处一条；spec 写到那一版就不报。
#[test]
fn a_field_inside_a_name_keyed_table_names_the_actual_key() {
    let manifest = json!({"secrets": {
        "admin_token": {"generate": {}, "show_owner": {"label": {"en": "Admin token"}}},
        "db_password": {"generate": {}}
    }});
    let found = problems(&document("0.7", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("x-wonton.secrets.admin_token.show_owner"),
        "{found:?}"
    );
    assert!(found[0].contains("\"0.8\""), "{found:?}");
    assert!(problems(&document("0.8", manifest, plain())).is_empty());
}

/// `input` 也是 0.8 的写法，报错写实际的密钥名。
#[test]
fn an_input_secret_needs_0_8() {
    let manifest = json!({"secrets": {
        "brave_key": {"input": {"title": {"en": "Brave key"}}}
    }});
    let found = problems(&document("0.7", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("x-wonton.secrets.brave_key.input"),
        "{found:?}"
    );
    assert!(problems(&document("0.8", manifest, plain())).is_empty());
}

#[test]
fn base64url_secret_encoding_needs_spec_0_14() {
    let manifest =
        json!({"secrets": {"key": {"generate": {"bytes": 32, "encoding": "base64url"}}}});
    let found = problems(&document("0.13", manifest.clone(), plain()));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("x-wonton.secrets.key.generate.encoding: base64url"),
        "{found:?}"
    );
}

#[test]
fn other_secret_encodings_stay_at_the_old_spec() {
    let manifest = json!({"secrets": {"key": {"generate": {"encoding": "base64"}}}});
    assert!(problems(&document("0.13", manifest, plain())).is_empty());
}
