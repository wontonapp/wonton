//! 取消：只在拉镜像时能取消，晚了就不行。

use wonton_protocol::CoreUpgradePhase as Phase;

use super::common::*;

#[tokio::test]
async fn canceling_only_works_while_pulling() {
    let s = scene();
    let refused = s.upgrades.cancel(&langs()).await.unwrap_err();
    assert_eq!(refused.kind(), "too_late");

    s.ready().await;
    s.upgrades.start("sha256:new", &langs()).await.unwrap();
    s.upgrades.cancel(&langs()).await.unwrap();
    assert!(s.layout.cancel_path(&s.state().id).exists());

    let mut moved_on = s.state();
    moved_on.enter(Phase::BackingUp, s.now());
    s.write_state(&moved_on);
    let refused = s.upgrades.cancel(&langs()).await.unwrap_err();
    assert_eq!(refused.kind(), "too_late");
}
