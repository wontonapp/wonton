//! 家人设备、核心接口和拒绝原因的帮手。

use super::*;

impl Home {
    /// 家人 `username` 的一台已配对设备。
    pub(in crate::gateway) fn member_device(&self, username: &str) -> EndpointId {
        self.members
            .invite(crate::members::MemberRecord {
                invited_by: None,
                username: username.to_owned(),
                user_id: format!("@{username}:test"),
                display_name: username.to_owned(),
                email: None,
                status: wonton_protocol::MemberStatus::Invited,
                role_id: "friend".to_owned(),
                wants_private_bot: true,
                private_bot: None,
                pairing_code_hash: None,
                pairing_code_expires_at_ms: None,
            })
            .unwrap();
        let device = SecretKey::generate().public();
        self.tunnel
            .devices
            .add_if(device, None, Some(username.to_owned()), |_| true)
            .unwrap();
        device
    }

    /// 某台设备请求核心的接口（`/_wonton/…`）。
    pub(in crate::gateway) async fn core_as(
        &self,
        device: EndpointId,
        method: Method,
        path: &str,
        body: Value,
    ) -> (StatusCode, HeaderMap, Value) {
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        self.send(
            method,
            CORE,
            path,
            Some(device),
            "127.0.0.1:50000",
            None,
            body,
        )
        .await
    }

    pub(in crate::gateway) fn phone(&self) -> EndpointId {
        self.phone
    }

    pub(in crate::gateway) fn refusal<'a>(&self, headers: &'a HeaderMap) -> Option<&'a str> {
        headers
            .get("x-wonton-error")
            .and_then(|value| value.to_str().ok())
    }
}
