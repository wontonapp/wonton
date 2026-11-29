//! 房间里的 Bot 随授权加入和移出。

use super::*;

#[tokio::test]
async fn grants_add_the_bots_of_a_room() {
    let home = home().await;
    let id = home.f.shared_with_owner("photos/a.jpg", b"photo");
    home.f
        .host
        .rooms
        .lock()
        .unwrap()
        .insert("!room:home".into(), vec!["hermes".into()]);
    let path = format!("{}/grants", info(&id));
    let reply = home.post(&path, &json!({"room": "!room:home"})).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({"bots": ["hermes"]}));
    assert!(
        home.f
            .files
            .authorize(&id, &Accessor::Bot("hermes".into()), &any_langs())
            .await
            .is_ok()
    );

    let bot = format!("{path}/hermes");
    assert_eq!(
        home.call(Method::DELETE, &bot).await.status,
        StatusCode::NO_CONTENT
    );
    assert!(
        home.f
            .files
            .authorize(&id, &Accessor::Bot("hermes".into()), &any_langs())
            .await
            .is_err()
    );
    assert_eq!(
        home.call(Method::DELETE, &bot).await.status,
        StatusCode::NO_CONTENT
    );
    home.post(&path, &json!({"room": "!room:home"})).await;

    // 普通聊天里发链接：没有 Bot，什么都不加。
    let reply = home.post(&path, &json!({"room": "!people:home"})).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), json!({"bots": []}));

    let reply = home.post(&path, &json!({"wrong": 1})).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_kind(), "invalid_input");

    // 主人自己看不了的文件，不能转授给 Bot。
    let bots_only = home.f.shared_with_bot("photos/b.jpg", "other");
    let path = format!("{}/grants", info(&bots_only));
    let reply = home.post(&path, &json!({"room": "!room:home"})).await;
    assert_eq!(reply.error_kind(), "not_shared");
    assert!(
        home.f
            .files
            .authorize(&bots_only, &Accessor::Bot("hermes".into()), &any_langs())
            .await
            .is_err()
    );
}
