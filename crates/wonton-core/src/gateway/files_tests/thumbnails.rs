//! 缩略图是不带原图元数据的小图。

use super::*;

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::RgbImage::new(width, height)
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .unwrap();
    out.into_inner()
}

#[tokio::test]
async fn thumbnails_are_small_jpegs_without_the_original_metadata() {
    let home = home().await;
    let mut photo = jpeg(1600, 1000);
    // JPEG 的第一段后面塞一段 COM，里面写上“拍摄地点”：缩略图不能带出去。
    let comment = b"\xFF\xFE\x00\x10GPS-SECRET-HERE!";
    photo.splice(2..2, comment.iter().copied());
    let id = home.f.shared_with_owner("photos/a.jpg", &photo);
    let reply = home.get(&format!("{}/thumbnail", info(&id))).await;
    assert_eq!(
        reply.status,
        StatusCode::OK,
        "{:?}",
        String::from_utf8_lossy(&reply.body)
    );
    assert_eq!(reply.header(header::CONTENT_TYPE), "image/jpeg");
    assert_eq!(reply.header(header::X_CONTENT_TYPE_OPTIONS), "nosniff");
    let thumbnail = image::load_from_memory(&reply.body).unwrap();
    assert_eq!((thumbnail.width(), thumbnail.height()), (800, 500));
    assert!(!reply.body.windows(10).any(|w| w == b"GPS-SECRET"));

    // 小图不放大。
    let id = home.f.shared_with_owner("photos/small.jpg", &jpeg(100, 50));
    let reply = home.get(&format!("{}/thumbnail", info(&id))).await;
    let thumbnail = image::load_from_memory(&reply.body).unwrap();
    assert_eq!((thumbnail.width(), thumbnail.height()), (100, 50));
}

#[tokio::test]
async fn files_without_a_thumbnail_say_so() {
    let home = home().await;
    let id = home.f.shared_with_owner("docs/a.pdf", b"%PDF");
    let reply = home.get(&format!("{}/thumbnail", info(&id))).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(reply.error_kind(), "not_viewable");

    // 名字说是图片，内容不是。
    let id = home.f.shared_with_owner("photos/fake.jpg", b"not an image");
    let reply = home.get(&format!("{}/thumbnail", info(&id))).await;
    assert_eq!(reply.error_kind(), "not_viewable");
}
