//! 推送登记：跨重启保留、换推送地址不改 pushkey、只给核心读；非法订阅拒绝。

use super::common::*;

#[tokio::test]
async fn registrations_survive_a_restart_and_keep_their_pushkey() {
    let home = Home::start().await;
    let moved = Subscription::new("https://ntfy.example/upMoved?up=1", UA_PUBLIC, AUTH).unwrap();
    let again = home.push.register(home.device, moved.clone()).unwrap();
    assert_eq!(again.pushkey, home.pushkey, "换了推送地址，pushkey 不变");

    let path = home.dir.path().join("push.json");
    let reopened = Push::open(&path, home.devices.clone(), home.server, None).unwrap();
    let registration = reopened.registration(&home.device).unwrap();
    assert_eq!(registration.pushkey, home.pushkey);
    assert_eq!(registration.subscription, moved);
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "认证密钥在里面，只给核心读");
    let printed = format!("{registration:?}");
    assert!(
        !printed.contains(AUTH) && !printed.contains("upMoved") && !printed.contains(&home.pushkey),
        "Debug 不能带出认证密钥、推送地址的路径和 pushkey：{printed}"
    );

    assert!(reopened.unregister(&home.device).unwrap());
    assert!(!reopened.unregister(&home.device).unwrap());
    let restarted = Push::open(&path, home.devices.clone(), home.server, None).unwrap();
    assert!(restarted.registration(&home.device).is_none());
}

#[test]
fn invalid_subscriptions_are_refused() {
    let compressed = {
        let mut key = URL_SAFE_NO_PAD.decode(UA_PUBLIC).unwrap();
        key[0] = 0x02;
        URL_SAFE_NO_PAD.encode(key)
    };
    let off_curve = URL_SAFE_NO_PAD.encode([&[0x04u8][..], &[0u8; 64]].concat());
    let short_auth = URL_SAFE_NO_PAD.encode([0u8; 15]);
    for (endpoint, p256dh, auth) in [
        ("ftp://ntfy.example/up", UA_PUBLIC, AUTH),
        ("not a url", UA_PUBLIC, AUTH),
        ("https://ntfy.example/up", compressed.as_str(), AUTH),
        ("https://ntfy.example/up", off_curve.as_str(), AUTH),
        ("https://ntfy.example/up", "!!!", AUTH),
        ("https://ntfy.example/up", UA_PUBLIC, short_auth.as_str()),
    ] {
        assert!(
            matches!(
                Subscription::new(endpoint, p256dh, auth),
                Err(PushError::Invalid(_))
            ),
            "{endpoint} {p256dh} {auth}"
        );
    }
    let padded = format!("{AUTH}==");
    assert!(
        Subscription::new("https://ntfy.example/up", UA_PUBLIC, &padded).is_ok(),
        "带 = 填充的 base64url 也接受"
    );
}
