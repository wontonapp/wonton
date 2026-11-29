//! 清理：传完的放好，放弃的删掉，不知道是谁的文件放够久才删。

use super::*;

#[tokio::test]
async fn sweeping_places_finished_uploads_and_clears_abandoned_ones() {
    let (home, _, tusd) = home().await;
    let finished = home.pending(tusd, 5, b"hello").await;
    let partial = home.pending(tusd, 5, b"he").await;
    let uploads = home.f.uploads_dir();
    let orphan = uploads.join("zzzz.info");
    std::fs::write(&orphan, "{}").unwrap();

    home.f.files.sweep(now_secs()).await;
    assert_eq!(home.get(&info(&finished)).await.status, StatusCode::OK);
    assert!(uploads.join(partial.as_str()).exists(), "还在传的不动");
    assert!(orphan.exists(), "不知道是谁的文件，放够久才删");

    let later = now_secs() + crate::files::uploads::STALE_SECS + 60;
    // 把链接发出去，免得传完的这条在同一个 24 小时里到期。
    home.f
        .files
        .send_to_devices(&finished, &any_langs())
        .await
        .unwrap();
    home.f.files.sweep(later).await;
    assert!(!uploads.join(partial.as_str()).exists());
    assert!(!orphan.exists());
    let reply = home.send(home.tus(Method::HEAD, &partial)).await;
    assert_eq!(reply.error_kind(), "file_unknown");
    assert_eq!(
        home.get(&info(&finished)).await.status,
        StatusCode::OK,
        "传完的不受影响"
    );
}
