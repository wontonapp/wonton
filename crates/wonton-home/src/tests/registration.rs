//! 登记、邀请的一次性消费和重复登记的响应重发。

use super::*;

#[tokio::test]
async fn registration_recovers_response_without_reusing_invite_or_label() {
    let fixture = Fixture::new().await;
    let invite = fixture.invite().await;
    let first = fixture.register(&key(1), &invite).await;
    let label = first["home"].as_str().unwrap();
    assert_eq!(label.len(), 8);
    assert!(
        label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
    );
    assert_eq!(first["domain"], format!("{label}.homes.test"));
    assert_eq!(first["acme_dns_url"], "https://names.homes.test/acme");
    let second = fixture
        .request(&key(1), "POST", "/homes", json!({"invite":invite}))
        .await;
    assert_eq!(second.status(), 200);
    let second: Value = second.json().await.unwrap();
    assert_eq!(first["home"], second["home"]);
    assert_ne!(first["frp_token"], second["frp_token"]);
    assert_eq!(
        fixture
            .request(&key(2), "POST", "/homes", json!({"invite":invite}))
            .await
            .status(),
        403
    );
    assert_eq!(fixture.backend.next.load(Ordering::SeqCst), 2);
    assert_eq!(
        fixture
            .hook(
                "Login",
                label,
                first["frp_token"].as_str().unwrap(),
                json!({})
            )
            .await["reject"],
        true
    );
    assert_eq!(
        fixture
            .hook(
                "Login",
                label,
                second["frp_token"].as_str().unwrap(),
                json!({})
            )
            .await["reject"],
        false
    );
    assert_eq!(
        fixture
            .request(&key(1), "DELETE", &format!("/homes/{label}"), json!({}))
            .await
            .status(),
        200
    );
    assert_eq!(
        fixture
            .request(&key(1), "POST", "/homes", json!({"invite":invite}))
            .await
            .status(),
        403
    );
    assert!(fixture.app.store.lock().await.data.homes[label].deleted);
    let latest = fixture.backend.patches.lock().await.last().unwrap().clone();
    assert!(
        latest["rrsets"]
            .as_array()
            .unwrap()
            .iter()
            .all(|rr| rr["changetype"] == "DELETE")
    );
}

#[tokio::test]
async fn invite_consumption_is_atomic_across_concurrent_endpoints() {
    let fixture = Fixture::new().await;
    let invite = fixture.invite().await;
    let a = key(1);
    let b = key(2);
    let (left, right) = tokio::join!(
        fixture.request(&a, "POST", "/homes", json!({"invite":invite})),
        fixture.request(&b, "POST", "/homes", json!({"invite":invite}))
    );
    let statuses = [left.status().as_u16(), right.status().as_u16()];
    assert!(statuses == [201, 403] || statuses == [403, 201]);
    assert_eq!(fixture.app.store.lock().await.data.homes.len(), 1);
}
