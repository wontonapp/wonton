//! 验证码绑定好友及其代次、客户端和步骤，只能使用一次；过期和容量到顶都拒绝。

use super::super::*;
use super::common::{peer, permits};

#[test]
fn verifier_capabilities_are_peer_client_step_bound_and_one_use() {
    let entries = Continuations::default();
    let bob = peer();
    entries
        .insert(
            &bob,
            "app.game",
            Step::Login,
            "secret".into(),
            100,
            permits(1),
        )
        .unwrap();
    let alice = SharePeer {
        user_id: "@alice:example.org".into(),
        ..peer()
    };
    let renewed = SharePeer {
        generation: 8,
        ..peer()
    };
    for (who, client, step) in [
        (&alice, "app.game", Step::Login),
        (&renewed, "app.game", Step::Login),
        (&bob, "app.other", Step::Login),
        (&bob, "app.game", Step::Consent),
    ] {
        assert!(
            entries
                .check(who, client, step, "secret", 101, &permits(1), true)
                .is_err()
        );
    }
    assert!(
        entries
            .check(
                &bob,
                "app.game",
                Step::Login,
                "unknown-owner-verifier",
                101,
                &permits(1),
                true
            )
            .is_err()
    );
    assert!(
        entries
            .check(
                &bob,
                "app.game",
                Step::Login,
                "secret",
                101,
                &permits(2),
                false
            )
            .is_err()
    );
    entries
        .check(
            &bob,
            "app.game",
            Step::Login,
            "secret",
            101,
            &permits(1),
            false,
        )
        .unwrap();
    entries
        .check(
            &bob,
            "app.game",
            Step::Login,
            "secret",
            101,
            &permits(1),
            true,
        )
        .unwrap();
    assert!(
        entries
            .check(
                &bob,
                "app.game",
                Step::Login,
                "secret",
                101,
                &permits(1),
                true
            )
            .is_err()
    );
}

#[test]
fn verifier_expiry_is_exact_and_capacity_fails_closed() {
    let entries = Continuations::default();
    entries
        .insert(
            &peer(),
            "app.game",
            Step::Consent,
            "last".into(),
            100,
            permits(1),
        )
        .unwrap();
    entries
        .check(
            &peer(),
            "app.game",
            Step::Consent,
            "last",
            100 + CONTINUATION_TTL_MS - 1,
            &permits(1),
            false,
        )
        .unwrap();
    assert!(
        entries
            .check(
                &peer(),
                "app.game",
                Step::Consent,
                "last",
                100 + CONTINUATION_TTL_MS,
                &permits(1),
                false
            )
            .is_err()
    );
    for i in 0..MAX_CONTINUATIONS {
        entries
            .insert(
                &peer(),
                "app.game",
                Step::Login,
                i.to_string(),
                100,
                permits(1),
            )
            .unwrap();
    }
    assert_eq!(entries.0.lock().unwrap().len(), MAX_CONTINUATIONS);
    assert!(
        entries
            .insert(
                &peer(),
                "app.game",
                Step::Login,
                "overflow".into(),
                100,
                permits(1)
            )
            .is_err()
    );
    entries
        .insert(
            &peer(),
            "app.game",
            Step::Login,
            "fresh".into(),
            100 + CONTINUATION_TTL_MS,
            permits(1),
        )
        .unwrap();
    assert_eq!(entries.0.lock().unwrap().len(), 1);
}
