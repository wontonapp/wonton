//! 播放失败的原因：按当时发生的事说，格式、核心报错、断了都分得清；同时问只给一个地址。

use super::*;

#[tokio::test]
async fn a_player_failure_with_a_healthy_home_is_the_format() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.mp4", b"abc", "v1");
    let problem = playback_problem(&world, file).await;
    assert_eq!(problem.reason, FileFailure::UnsupportedFormat);
}

#[tokio::test]
async fn a_player_failure_with_a_core_error_says_so() {
    let world = World::start().await;
    let problem = playback_problem(&world, id(9)).await;
    assert_eq!(problem.reason, FileFailure::FileUnknown);
}

#[tokio::test]
async fn a_player_failure_without_a_home_is_the_connection() {
    let dir = tempfile::tempdir().unwrap();
    let phone = wonton_client::ClientCore::with_network(
        dir.path().to_str().unwrap(),
        wonton_client::Network::DirectOnly,
    )
    .unwrap();
    let problem = phone.file_playback_problem(id(1)).await;
    assert_eq!(problem.reason, FileFailure::TransportUnavailable);
}

/// 放的时候断了，等主人看到时隧道又好了：不能说成格式不支持。
#[tokio::test]
async fn a_connection_lost_while_playing_is_remembered() {
    let mut world = World::start().await;
    let file = world.core.lock().serve("a.mp4", b"abc", "v1");
    let url = world.phone().file_stream_url(file.clone()).await.unwrap();

    let port = world.stop_server();
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let answer = client.get(&url).send().await.unwrap();
    assert!(!answer.status().is_success());
    world.start_server(port).await;

    let problem = playback_problem(&world, file).await;
    assert_eq!(problem.reason, FileFailure::TransportUnavailable);
}

/// 播放的这一趟核心报了错：壳问起来按当时说。等问的时候已经恢复了的话，再问一遍会把
/// 核心报过的错说成“放不了这个格式”。
#[tokio::test]
async fn a_playback_failure_names_what_the_core_said_at_the_time() {
    let world = World::start().await;
    let file = world.core.lock().serve("a.mp4", b"abc", "v1");
    let url = world.phone().file_stream_url(file.clone()).await.unwrap();

    world.core.lock().services_down = true;
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let answer = client.get(&url).send().await.unwrap();
    assert_eq!(answer.status(), 503);
    // 等壳问原因的时候家里已经恢复了。
    world.core.lock().services_down = false;

    let problem = playback_problem(&world, file).await;
    assert_eq!(problem.reason, FileFailure::ServiceUnavailable);
}

#[tokio::test]
async fn players_asking_at_the_same_time_get_one_address() {
    let world = World::start().await;
    let (first, second) = world.core.lock().serve_two();
    let (one, other) = tokio::join!(
        world.phone().file_stream_url(first),
        world.phone().file_stream_url(second)
    );
    let port = |url: String| url::Url::parse(&url).unwrap().port();
    assert_eq!(port(one.unwrap()), port(other.unwrap()));
}
