//! 好友声明不套主人的组和邮箱。

use serde_json::json;

#[test]
fn friend_claims_never_include_admin_groups_or_the_owner_email() {
    let friend = crate::owner::Owner {
        username: "bob-plugin".into(),
        display_name: "Bob".into(),
        email: None,
    };
    let claims = crate::oidc::id_token_claims(
        &friend,
        &["profile".into(), "email".into(), "groups".into()],
        false,
        &["admin".into(), "owner".into()],
        None,
        None,
    );
    assert_eq!(claims["preferred_username"], "bob-plugin");
    assert_eq!(claims["groups"], json!(["user"]));
    // 好友的邮箱是按固定用户名派生的内部地址，不套主人的邮箱和组。
    assert_eq!(claims["email"], "bob-plugin@wonton.internal");
    assert_eq!(claims["email_verified"], json!(true));
}
