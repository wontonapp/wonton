use crate::owner::Owner;
use serde_json::{Value, json};
use wonton_protocol::{Capability, OIDC_USER_GROUP};

/// 客户端可以申请的 scope；`groups` 让应用按家庭角色授权。
pub const CLIENT_SCOPES: &[&str] = &["openid", "profile", "email", "groups", "offline_access"];

/// 只授予客户端可申请范围内的 scope。
pub fn granted_scopes(requested: &[String]) -> Vec<String> {
    requested
        .iter()
        .filter(|s| CLIENT_SCOPES.contains(&s.as_str()))
        .cloned()
        .collect()
}

/// ID 令牌里的用户声明，按授予的 scope 取舍。插件只看到通用的 `user` 组，以及当前应用的能力。
/// Hydra 把 `session.id_token` 的声明同时用作 ID 令牌和 userinfo 的内容。
pub fn id_token_claims(
    owner: &Owner,
    granted: &[String],
    plugin_admin: bool,
    admin_groups: &[String],
    role_claim: Option<&crate::plugin::manifest::RoleClaim>,
    locale: Option<&str>,
) -> Value {
    let has = |scope: &str| granted.iter().any(|s| s == scope);
    let mut claims = serde_json::Map::new();
    if has("profile") {
        claims.insert("name".into(), json!(owner.display_name));
        claims.insert("preferred_username".into(), json!(owner.username));
        if let Some(locale) = locale {
            claims.insert("locale".into(), json!(locale));
        }
    }
    if has("email") {
        claims.insert(
            "email".into(),
            json!(crate::owner::internal_email(&owner.username)),
        );
        claims.insert("email_verified".into(), json!(true));
    }
    if has("groups") {
        let mut groups = vec![OIDC_USER_GROUP.to_owned()];
        if plugin_admin {
            groups.push(Capability::PluginAdmin.as_str().to_owned());
            groups.extend(admin_groups.iter().cloned());
        }
        claims.insert("groups".into(), json!(groups));
    }
    if let Some(claim) = role_claim {
        claims.insert(
            claim.name.clone(),
            json!(if plugin_admin {
                &claim.admin
            } else {
                &claim.user
            }),
        );
    }
    Value::Object(claims)
}
