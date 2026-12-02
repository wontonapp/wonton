//! Bot 头在路由前校验，合法的只转发一次，连接头里列出的也照样处理。

use super::*;

#[tokio::test]
async fn bot_headers_are_validated_before_routing_and_forwarded_once() {
    let app = Router::new().fallback(|req: Request| async move {
        assert_eq!(req.headers()["x-wonton-plugin"], "app.consumer");
        let bots: Vec<_> = req.headers().get_all("x-wonton-bot").iter().collect();
        assert!(bots.len() <= 1);
        bots.first()
            .map_or("none".to_owned(), |bot| bot.to_str().unwrap().to_owned())
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = Endpoint::Tcp(listener.local_addr().unwrap().to_string());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let h = Harness::start(None).await;
    register(&h, "torrent_client", "  wants: [torrent_client]");
    source(&h);
    connect(&h, "torrent_client", endpoint.clone());
    caller_bot(&h);
    for name in [
        None,
        Some("unknown"),
        Some("deleted"),
        Some("default, unknown"),
    ] {
        let mut req = request(&h, "torrent_client", "/", Body::empty());
        if let Some(name) = name {
            req.headers_mut()
                .insert("x-wonton-bot", name.parse().unwrap());
        }
        let response = h.http.send(req).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.into_body().collect().await.unwrap().to_bytes(),
            "none"
        );
    }
    let mut req = request(&h, "torrent_client", "/", Body::empty());
    req.headers_mut()
        .insert("x-wonton-bot", "default".parse().unwrap());
    let response = h.http.send(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.into_body().collect().await.unwrap().to_bytes(),
        "default"
    );
    let mut req = request(&h, "torrent_client", "/", Body::empty());
    req.headers_mut()
        .insert("x-wonton-bot", " default ".parse().unwrap());
    req.headers_mut().insert(
        header::CONNECTION,
        "X-Wonton-Bot, X-Wonton-Plugin".parse().unwrap(),
    );
    let response = h.http.send(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.into_body().collect().await.unwrap().to_bytes(),
        "default"
    );
    for second in ["default", "unknown"] {
        let mut req = request(&h, "torrent_client", "/", Body::empty());
        req.headers_mut()
            .append("x-wonton-bot", "default".parse().unwrap());
        req.headers_mut()
            .append("x-wonton-bot", second.parse().unwrap());
        assert_eq!(
            h.http.send(req).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
    }
    h.manager
        .bot_records_for_test(&PluginId::parse("app.consumer").unwrap(), &[]);
    let mut req = request(&h, "torrent_client", "/", Body::empty());
    req.headers_mut()
        .insert("x-wonton-bot", "default".parse().unwrap());
    let response = h.http.send(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.into_body().collect().await.unwrap().to_bytes(),
        "none"
    );
}
