//! 卸载：保留数据的处置、只删自己的卷、重装复用旧卷。

use super::*;

#[tokio::test]
async fn removal_retries_data_cleanup_and_checks_keeper_before_side_effects() {
    let bed = Bed::start().await;
    let reference = bed
        .manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    assert!(
        bed.manager
            .remove_member_bot(&reference, "bob", false)
            .await
            .is_err()
    );
    assert!(bed.docker.containers().contains(&container("alice")));
    let data = bed.dir.path().join("apps/app-test/bots/alice");
    std::fs::remove_dir_all(&data).unwrap();
    std::fs::write(&data, b"blocks directory removal").unwrap();
    assert!(
        bed.manager
            .remove_member_bot(&reference, "alice", false)
            .await
            .is_err()
    );
    assert!(
        bed.manager
            .store
            .bots()
            .entry(&id(), "alice")
            .unwrap()
            .is_some()
    );
    std::fs::remove_file(&data).unwrap();
    std::fs::create_dir(&data).unwrap();
    bed.manager
        .remove_member_bot(&reference, "alice", false)
        .await
        .unwrap();
    assert!(!data.exists());
    assert!(
        bed.manager
            .store
            .bots()
            .entry(&id(), "alice")
            .unwrap()
            .is_none()
    );
    std::fs::create_dir(&data).unwrap();
    bed.manager
        .remove_member_bot(&reference, "alice", false)
        .await
        .unwrap();
    assert!(!data.exists());
}

#[tokio::test]
async fn keep_data_removal_keeps_files_but_revokes_the_device_and_bus_identity() {
    let bed = Bed::start().await;
    let reference = bed
        .manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    let entry = bed
        .manager
        .store
        .bots()
        .entry(&id(), "alice")
        .unwrap()
        .unwrap();
    let data = bed.dir.path().join("apps/app-test/bots/alice");
    std::fs::write(data.join("memory"), b"keep me").unwrap();
    bed.manager
        .remove_member_bot(&reference, "alice", true)
        .await
        .unwrap();
    bed.manager
        .remove_member_bot(&reference, "alice", true)
        .await
        .unwrap();
    assert_eq!(std::fs::read(data.join("memory")).unwrap(), b"keep me");
    assert!(bed.manager.bot_by_token(&id(), &entry.bus_token).is_none());
    assert!(
        !bed.matrix
            .state()
            .tokens
            .values()
            .any(|login| login.0 == entry.account.user_id)
    );
    assert!(!bed.matrix.state().user(&entry.account.user_id).deactivated);
    assert!(
        bed.manager
            .remove_member_bot(&reference, "bob", false)
            .await
            .is_err()
    );
    bed.manager
        .remove_member_bot(&reference, "alice", false)
        .await
        .unwrap();
    assert!(!data.exists());
    assert!(bed.matrix.state().user(&entry.account.user_id).deactivated);
}

#[tokio::test]
async fn deleting_a_bot_removes_only_its_own_volume() {
    let bed = Bed::start().await;
    bed.docker.set_image_volumes("echo", &["/cache"]);
    let alice = bed
        .manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    bed.manager
        .ensure_member_bot(&id(), "bob", "bob")
        .await
        .unwrap();
    let before = bed.docker.volumes();
    let alice_volume = before
        .iter()
        .find(|v| v.contains("--alice"))
        .cloned()
        .expect("alice 的稳定卷");
    let bob_volume = before
        .iter()
        .find(|v| v.contains("--bob"))
        .cloned()
        .expect("bob 的稳定卷");
    bed.manager
        .remove_member_bot(&alice, "alice", false)
        .await
        .unwrap();
    let after = bed.docker.volumes();
    assert!(!after.contains(&alice_volume), "删 Bot 不留数据要删它的卷");
    assert!(after.contains(&bob_volume), "别的 Bot 的卷不能连坐");
}

#[tokio::test]
async fn reinstalling_a_bot_after_uninstall_keeps_the_same_volume() {
    let bed = Bed::start().await;
    bed.docker.set_image_volumes("echo", &["/cache"]);
    let alice = bed
        .manager
        .ensure_member_bot(&id(), "alice", "alice")
        .await
        .unwrap();
    let volume = bed
        .docker
        .volumes()
        .into_iter()
        .find(|v| v.contains("--alice"))
        .expect("alice 的稳定卷");
    bed.manager
        .remove_member_bot(&alice, "alice", true)
        .await
        .unwrap();
    assert!(
        bed.docker.volumes().contains(&volume),
        "卸载保数据时卷要留着"
    );
    bed.manager
        .uninstall(&id(), false, &super::langs())
        .await
        .unwrap();
    bed.manager
        .install(&compose("echo"), &permissions(), super::langs())
        .await
        .unwrap();
    assert!(
        bed.docker.volumes().contains(&volume),
        "重装要挂回原来的卷，不能新建一个"
    );
}
