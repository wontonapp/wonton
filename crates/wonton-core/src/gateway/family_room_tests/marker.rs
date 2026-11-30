//! 别人建的群带着家庭标记时，家人也不会被塞进去。

use super::common::*;

#[tokio::test]
async fn a_family_marker_in_someone_elses_room_cannot_receive_family_members() {
    let f = Family::start().await;
    let stranger = f.matrix.login("stranger", "Phone").await.unwrap();
    let session = f.matrix.session(&stranger);
    let room = session
        .create_family_room("Fake family", &serde_json::Map::new())
        .await
        .unwrap();
    session
        .invite(&room, &f.matrix.admin_user_id())
        .await
        .unwrap();
    f.matrix.core_session().join(&room).await.unwrap();
    session.logout().await.unwrap();
    f.join("alice", "family").await;
    assert_ne!(f.room(), room);
    f.assert_people(&f.room(), &[("alice", 0)]);
    assert!(!f.fake.state().rooms[&room].members.contains("@alice:test"));
    assert!(!f.fake.state().rooms[&room].members.contains("@owner:test"));
}
