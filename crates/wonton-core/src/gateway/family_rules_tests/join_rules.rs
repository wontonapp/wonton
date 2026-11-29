//! 改房间的 join_rules：改成公开不放行，别的规则照转。

use super::*;

#[tokio::test]
async fn making_the_join_rules_public_is_refused_but_other_rules_pass() {
    let home = Home::start(SendLimits::default()).await;
    home.seed_room(ROOM);
    let (status, headers, body) = home
        .bot(
            Method::PUT,
            &format!("/_matrix/client/v3/rooms/{ROOM}/state/m.room.join_rules"),
            json!({"join_rule": "public"}),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(home.refusal(&headers), Some("public_room"));
    // 编码过的写法也认得。
    let (status, headers, _) = home
        .bot(
            Method::PUT,
            &format!("/_matrix/client/v3/rooms/{ROOM}/state/m%2eroom%2ejoin%5frules/"),
            json!({"join_rule": "public"}),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(home.refusal(&headers), Some("public_room"));
    // 别的 join_rules 照常转给上游（假 Tuwunel 没有这个路由，回显收到的路径）。
    let (status, _, body) = home
        .bot(
            Method::PUT,
            &format!("/_matrix/client/v3/rooms/{ROOM}/state/m.room.join_rules"),
            json!({"join_rule": "invite"}),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(
        body["path"],
        format!("/_matrix/client/v3/rooms/{ROOM}/state/m.room.join_rules")
    );
    // 带非空状态键的是另一条状态事件，改不到房间的 join_rules，照常转发。
    let path = format!("/_matrix/client/v3/rooms/{ROOM}/state/m.room.join_rules/extra");
    let (status, _, body) = home
        .bot(Method::PUT, &path, json!({"join_rule": "public"}))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["path"], path, "转发到上游了");
}
