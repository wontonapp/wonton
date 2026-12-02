//! 上传边走隧道边落到 tusd 的文件里：断开后接着传，传完成为正式文件，重名加序号。

use super::*;

const CHUNK: usize = 256 << 10;

/// 请求体由 `chunks` 喂进来的 PATCH。
fn patch_body(mut chunks: mpsc::Receiver<Bytes>) -> Body {
    Body::from_stream(stream::poll_fn(move |cx| {
        chunks
            .poll_recv(cx)
            .map(|chunk| chunk.map(Ok::<_, Infallible>))
    }))
}

async fn wait_for_size(path: &Path, at_least: u64) {
    for _ in 0..200 {
        if std::fs::metadata(path).is_ok_and(|meta| meta.len() >= at_least) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("等了 10 秒 {} 还没到 {at_least} 字节", path.display());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "需要 Docker，用它起一次性的 tusd"]
async fn uploads_through_the_tunnel_stream_resume_and_end_as_a_file() {
    let s = setup().await;
    let data: Vec<u8> = (0..8 * (1 << 20)).map(|i: u32| (i % 251) as u8).collect();
    let size = data.len() as u64;
    let id = s.create(size).await;
    let path = format!("/_wonton/files/uploads/{id}");
    let stored = s.home.f.uploads_dir().join(id.as_str());
    assert_eq!(s.offset(&path).await, 0);

    // 只送一部分，请求还开着时 tusd 的文件就在长：字节是流式转发的，不是攒完才发。
    let (feed, chunks) = mpsc::channel(4);
    let request = s
        .tus(Method::PATCH, &path)
        .header("upload-offset", "0")
        .header("content-type", "application/offset+octet-stream")
        .body(patch_body(chunks))
        .unwrap();
    let http = s.phone.http();
    let patch = tokio::spawn(async move { http.send(request).await });
    for chunk in data[..4 * CHUNK].chunks(CHUNK) {
        feed.send(Bytes::copy_from_slice(chunk)).await.unwrap();
    }
    wait_for_size(&stored, CHUNK as u64).await;
    assert!(!patch.is_finished(), "请求还开着");

    // 断开，再问进度，从那里接着传。
    patch.abort();
    drop(feed);
    let offset = s.offset(&path).await;
    assert!(offset >= CHUNK as u64, "断开前的字节留着：{offset}");
    assert!(offset <= size);

    let rest = s
        .tus(Method::PATCH, &path)
        .header("upload-offset", offset.to_string())
        .header("content-type", "application/offset+octet-stream")
        .body(Body::from(
            data[usize::try_from(offset).unwrap()..].to_vec(),
        ))
        .unwrap();
    let finished = s.send(rest).await;
    assert_eq!(
        finished.status,
        StatusCode::NO_CONTENT,
        "{}",
        s.tusd.logs().unwrap_or_default()
    );
    assert_eq!(finished.offset(), size);

    // 最后一个 PATCH 回来时文件已经可用，不用再等。
    let info = s.call(Method::GET, &format!("/_wonton/files/{id}")).await;
    assert_eq!(info.status, StatusCode::OK);
    let info: serde_json::Value = serde_json::from_slice(&info.body).unwrap();
    assert_eq!(info["name"], "a.bin");
    assert_eq!(info["size"], size);
    assert_eq!(info["source"]["type"], "device");
    let content = s
        .call(Method::GET, &format!("/_wonton/files/{id}/content"))
        .await;
    assert_eq!(content.body, data);
    let placed = s.home.f.home_dir().join("transfers/a.bin");
    assert_eq!(std::fs::metadata(&placed).unwrap().len(), size);
    assert!(!stored.exists());

    let head = s.call(Method::HEAD, &path).await;
    assert_eq!(head.status, StatusCode::OK);
    assert_eq!(head.offset(), size);

    // 重名的加序号。
    let second = s.create(1).await;
    let request = s
        .tus(Method::PATCH, &format!("/_wonton/files/uploads/{second}"))
        .header("upload-offset", "0")
        .header("content-type", "application/offset+octet-stream")
        .body(Body::from("x"))
        .unwrap();
    assert_eq!(s.send(request).await.status, StatusCode::NO_CONTENT);
    assert!(s.home.f.home_dir().join("transfers/a (1).bin").exists());
}
