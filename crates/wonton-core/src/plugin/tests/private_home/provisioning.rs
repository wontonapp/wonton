//! 创建中断后复用预留的账号和房间；家人 Bot 不能要私有空间。

use super::*;

#[tokio::test]
async fn failed_creation_reuses_account_and_revokes_orphan_devices() {
    let bed = Bed::start().await;
    bed.docker
        .fail_next_create(&container("alice"), "injected create failure");
    assert!(
        bed.manager
            .ensure_member_bot(&id(), "alice", "alice")
            .await
            .is_err()
    );
    let partial = bed
        .manager
        .store
        .bots()
        .entry(&id(), "alice")
        .unwrap()
        .unwrap();
    assert!(partial.device_id.is_none());
    bed.manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    let ready = bed
        .manager
        .store
        .bots()
        .entry(&id(), "alice")
        .unwrap()
        .unwrap();
    assert_eq!(ready.account, partial.account);
    assert_eq!(ready.bus_token, partial.bus_token);
    assert_eq!(
        bed.matrix
            .state()
            .tokens
            .values()
            .filter(|login| login.0 == ready.account.user_id)
            .count(),
        1
    );
    assert!(
        bed.manager
            .ensure_member_bot(&id(), "alice", "bob")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn household_bot_cannot_get_a_private_space() {
    let bed = Bed::start().await;
    assert!(
        bed.manager
            .add_bot(&id(), "family", BotKeeper::Household)
            .await
            .is_err()
    );
    assert!(
        bed.manager
            .store
            .bots()
            .entry(&id(), "family")
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn reserved_matrix_account_survives_a_failed_provisioning_checkpoint() {
    let bed = Bed::start().await;
    let matrix = bed.manager.matrix().unwrap();
    let taken = std::collections::BTreeSet::new();
    let spec = crate::matrix::BotSpec {
        localpart: "reserved",
        taken: &taken,
        previous: None,
        device_name: "test",
        display_name: "Reserved",
        avatar: None,
        owner: "alice",
    };
    let account = matrix.reserve_bot_account(&spec).await.unwrap();
    assert!(!matrix.user_exists(&account.user_id).await.unwrap());
    let spec = crate::matrix::BotSpec {
        previous: Some(&account),
        ..spec
    };
    assert!(
        matrix
            .provision_bot_checkpointed(&spec, |_| {
                Err(crate::matrix::MatrixError::Invalid(
                    "injected persistence failure".into(),
                ))
            })
            .await
            .is_err()
    );
    assert!(matrix.user_exists(&account.user_id).await.unwrap());
    assert!(matrix.devices(&account.user_id).await.unwrap().is_empty());
    let retry = matrix.provision_bot(&spec).await.unwrap();
    assert_eq!(retry.account.user_id, account.user_id);
    assert!(!retry.account.home_room.is_empty());
    assert!(!matrix.user_exists("@reserved-2:test").await.unwrap());
    matrix
        .delete_device(&retry.account.user_id, &retry.device_id)
        .await
        .unwrap();
}

#[tokio::test]
async fn first_matrix_room_failure_keeps_the_reserved_account_for_retry() {
    let bed = Bed::start().await;
    bed.matrix.state().refuse_rooms = true;
    assert!(
        bed.manager
            .ensure_member_bot(&id(), "alice", "alice")
            .await
            .is_err()
    );
    assert!(bed.manager.bot_account(&id(), "alice").is_none());
    let reserved = bed
        .manager
        .store
        .bots()
        .pending(&id())
        .unwrap()
        .remove("alice")
        .unwrap();
    assert!(reserved.home_room.is_none());
    assert!(
        bed.manager
            .matrix()
            .unwrap()
            .devices(&reserved.user_id)
            .await
            .unwrap()
            .is_empty()
    );
    bed.matrix.state().refuse_rooms = false;
    bed.manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    let ready = bed
        .manager
        .store
        .bots()
        .entry(&id(), "alice")
        .unwrap()
        .unwrap();
    assert_eq!(ready.account.user_id, reserved.user_id);
    assert_eq!(ready.bus_token, reserved.bus_token);
    assert!(!ready.account.home_room.is_empty());
    assert!(
        !bed.manager
            .matrix()
            .unwrap()
            .user_exists("@test-alice-2:test")
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn missing_room_checkpoint_recovers_the_marked_room_instead_of_creating_another() {
    let bed = Bed::start().await;
    let matrix = bed.manager.matrix().unwrap();
    let taken = std::collections::BTreeSet::new();
    let spec = crate::matrix::BotSpec {
        localpart: "reserved-room",
        taken: &taken,
        previous: None,
        device_name: "test",
        display_name: "Reserved",
        avatar: None,
        owner: "alice",
    };
    let account = matrix.reserve_bot_account(&spec).await.unwrap();
    let spec = crate::matrix::BotSpec {
        previous: Some(&account),
        ..spec
    };
    let first = matrix.provision_bot(&spec).await.unwrap();
    matrix
        .delete_device(&first.account.user_id, &first.device_id)
        .await
        .unwrap();
    let rooms = bed.matrix.state().rooms.len();
    let recovered = matrix.provision_bot(&spec).await.unwrap();
    assert_eq!(recovered.account, first.account);
    assert_eq!(bed.matrix.state().rooms.len(), rooms);
    matrix
        .delete_device(&recovered.account.user_id, &recovered.device_id)
        .await
        .unwrap();
}
