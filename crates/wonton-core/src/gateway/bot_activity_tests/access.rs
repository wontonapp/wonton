//! 谁读得到活动：只认配对的隧道设备，主人的 Cookie 和主令牌都不算，跨站来源要拦。

use super::*;

#[tokio::test]
async fn only_paired_tunnel_devices_can_read_activity() {
    let h = Home::start(Duration::from_secs(60)).await;
    for authorization in [None, Some(format!("Bearer {TOKEN}"))] {
        let mut request = h.request(None, None);
        if let Some(authorization) = authorization {
            request
                .headers_mut()
                .insert(header::AUTHORIZATION, authorization.parse().unwrap());
        }
        assert_eq!(
            h.app.clone().oneshot(request).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
    }
    let stranger = TunnelPeer(SecretKey::generate().public());
    assert_eq!(
        h.app
            .clone()
            .oneshot(h.request(None, Some(stranger)))
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let mut cross_site = h.request(None, Some(h.peer));
    cross_site.headers_mut().insert(
        header::ORIGIN,
        "http://app-activity.wonton.localhost:18480"
            .parse()
            .unwrap(),
    );
    assert_eq!(
        h.app.clone().oneshot(cross_site).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let sid = h
        .gateway
        .sessions
        .create_core(&super::Person::owner("owner"));
    let mut cookie_request = h.request(None, None);
    cookie_request.headers_mut().insert(
        header::COOKIE,
        format!("{}={sid}", super::CORE_COOKIE).parse().unwrap(),
    );
    assert_eq!(
        h.app
            .clone()
            .oneshot(cookie_request)
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED,
    );
    let observed = h.report(None).await;
    assert_eq!(observed.bots[0].user_id, "@activity:test");
    h.tunnel().devices.remove(&h.peer.0).unwrap();
    assert_eq!(
        h.app
            .clone()
            .oneshot(h.request(None, Some(h.peer)))
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
}
