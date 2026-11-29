//! 收发请求的帮手：设备、Bot、长轮询和各类发消息。

use super::*;

impl Home {
    #[allow(clippy::too_many_arguments)] // 测试替身的请求参数就这几样，再包一层也是逐个填。
    pub(in crate::gateway) async fn send(
        &self,
        method: Method,
        host: &str,
        path: &str,
        peer: Option<EndpointId>,
        from: &str,
        token: Option<&str>,
        body: String,
    ) -> (StatusCode, HeaderMap, Value) {
        let mut builder = hyper::Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, host)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::CONTENT_LENGTH, body.len());
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let mut request = builder.body(Body::from(body)).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(from.parse::<SocketAddr>().unwrap()));
        if let Some(id) = peer {
            request.extensions_mut().insert(TunnelPeer(id));
        }
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, headers, body)
    }

    /// 设备（人）的请求，走 `matrix.<base>`。
    pub(in crate::gateway) async fn device(
        &self,
        method: Method,
        path: &str,
        body: Value,
    ) -> (StatusCode, HeaderMap, Value) {
        self.send(
            method,
            MATRIX_HOST,
            path,
            Some(self.phone),
            "127.0.0.1:50000",
            Some(DEVICE_TOKEN),
            body.to_string(),
        )
        .await
    }

    /// Bot 的请求，走 `matrix.wonton.internal`。
    pub(in crate::gateway) async fn bot(
        &self,
        method: Method,
        path: &str,
        body: Value,
    ) -> (StatusCode, HeaderMap, Value) {
        self.send(
            method,
            BOT_HOST,
            path,
            None,
            BOT,
            Some(BOT_TOKEN),
            body.to_string(),
        )
        .await
    }

    /// Bot 的长轮询同步。
    pub(in crate::gateway) async fn bot_sync(&self) -> (StatusCode, HeaderMap, Value) {
        self.bot(
            Method::GET,
            "/_matrix/client/v3/sync?timeout=0",
            Value::Null,
        )
        .await
    }

    /// Bot 在房间里说一句话。
    pub(in crate::gateway) async fn bot_says(
        &self,
        room: &str,
        txn: &str,
    ) -> (StatusCode, HeaderMap, Value) {
        self.bot(
            Method::PUT,
            &format!("/_matrix/client/v3/rooms/{room}/send/m.room.message/{txn}"),
            json!({"msgtype": "m.text", "body": "hi"}),
        )
        .await
    }

    /// 另一个插件的 Bot 在房间里发一条事件。
    pub(in crate::gateway) async fn other_sends(
        &self,
        room: &str,
        txn: &str,
        content: Value,
    ) -> (StatusCode, HeaderMap, Value) {
        let path = format!("/_matrix/client/v3/rooms/{room}/send/m.room.message/{txn}");
        self.send(
            Method::PUT,
            BOT_HOST,
            &path,
            None,
            OTHER,
            Some(OTHER_TOKEN),
            content.to_string(),
        )
        .await
    }

    /// 另一个插件的 Bot 说一句话。
    pub(in crate::gateway) async fn other_says(
        &self,
        room: &str,
        txn: &str,
    ) -> (StatusCode, HeaderMap, Value) {
        self.other_sends(room, txn, json!({"msgtype": "m.text", "body": "hey"}))
            .await
    }

    /// 人在房间里说一句话。
    pub(in crate::gateway) async fn human_says(
        &self,
        room: &str,
        txn: &str,
    ) -> (StatusCode, HeaderMap, Value) {
        self.device(
            Method::PUT,
            &format!("/_matrix/client/v3/rooms/{room}/send/m.room.message/{txn}"),
            json!({"msgtype": "m.text", "body": "我在"}),
        )
        .await
    }
}
