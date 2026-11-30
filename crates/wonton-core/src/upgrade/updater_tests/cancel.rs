//! 拉取时取消：主机分毫不动；别的升级留下的取消标记不算数。

use std::fs;

use super::super::fake_host::OLD;
use super::super::state::Outcome;
use super::common::*;

#[tokio::test]
async fn canceling_while_pulling_stops_before_anything_is_touched() {
    let s = scene();
    {
        let mut world = s.host.world();
        world.images.remove("tuwunel:1");
        world.cancel_at = Some(("pull tuwunel:1".to_owned(), s.layout.cancel_path("u1")));
    }
    s.run().await;

    assert_eq!(s.state().result, Some(Outcome::Canceled));
    assert_eq!(s.env_image(), OLD);
    assert!(!s.host.did("stop wonton-core"));
}

/// 旧的取消标记带着别的编号，取消不了这一次。
#[tokio::test]
async fn a_cancel_marker_of_another_upgrade_is_ignored() {
    let s = scene();
    fs::write(s.layout.cancel_path("older"), b"").unwrap();
    s.run().await;
    assert_eq!(s.state().result, Some(Outcome::Completed));
}
