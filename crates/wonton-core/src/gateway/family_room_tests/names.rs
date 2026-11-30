//! 家庭群里显示核心保存的称呼：家人自己的，和主人改过的。

use hyper::StatusCode;
use wonton_protocol::OwnerProfileUpdate;

use super::common::*;

#[tokio::test]
async fn the_family_room_shows_the_names_kept_by_the_core() {
    let f = Family::start().await;
    let (id, _) = f.pending_named("mia", "妈妈", "family");
    let reply = f.approve(&id).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    {
        let state = f.fake.state();
        assert_eq!(
            state.user("@mia:test").display_name.as_deref(),
            Some("妈妈")
        );
        assert_eq!(
            state.user("@owner:test").display_name,
            f.gateway.owner.profile().display_name
        );
        assert!(state.user(&f.matrix.admin_user_id()).display_name.is_some());
    }

    f.gateway
        .owner
        .update(&OwnerProfileUpdate {
            display_name: "爸爸".to_owned(),
            email: f.gateway.owner.email(),
        })
        .unwrap();
    f.fake
        .state()
        .users
        .get_mut("@mia:test")
        .unwrap()
        .display_name = None;
    let reply = f.retry().await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.text());
    let state = f.fake.state();
    assert_eq!(
        state.user("@mia:test").display_name.as_deref(),
        Some("妈妈")
    );
    assert_eq!(
        state.user("@owner:test").display_name.as_deref(),
        Some("爸爸")
    );
}
