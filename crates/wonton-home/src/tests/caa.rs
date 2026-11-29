//! 首个 CAA 生效，之后的改动有稳定冷却期。

use super::*;

#[tokio::test]
async fn caa_first_binding_is_effective_and_changes_have_stable_cooldown() {
    let fixture = Fixture::new().await;
    let response = fixture.register(&key(1), &fixture.invite().await).await;
    let home = response["home"].as_str().unwrap();
    let path = format!("/homes/{home}/caa");
    assert_eq!(
        fixture
            .request(
                &key(1),
                "PUT",
                &path,
                json!({"account_uri":"https://pebble.test/acct/1"})
            )
            .await
            .status(),
        200
    );
    let caa = fixture.backend.patches.lock().await.last().unwrap().clone();
    assert!(caa["rrsets"].as_array().unwrap().iter().any(|rr| {
        rr["type"] == "CAA"
            && rr["records"][0]["content"]
                .as_str()
                .unwrap()
                .contains("accounturi=https://pebble.test/acct/1")
    }));
    let second = fixture
        .request(
            &key(1),
            "PUT",
            &path,
            json!({"account_uri":"https://pebble.test/acct/2"}),
        )
        .await;
    assert_eq!(second.status(), 202);
    let pending: Value = second.json().await.unwrap();
    let repeated: Value = fixture
        .request(
            &key(1),
            "PUT",
            &path,
            json!({"account_uri":"https://pebble.test/acct/2"}),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(pending["pending"], repeated["pending"]);
    fixture
        .app
        .store
        .lock()
        .await
        .data
        .homes
        .get_mut(home)
        .unwrap()
        .pending_caa
        .as_mut()
        .unwrap()
        .effective_at = now() - 1;
    fixture.app.reconcile().await.unwrap();
    assert_eq!(
        fixture.app.store.lock().await.data.homes[home]
            .caa
            .as_ref()
            .unwrap()
            .account_uri,
        "https://pebble.test/acct/2"
    );
}
