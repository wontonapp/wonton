//! 推送按 RFC 8291 加密：设备解得开，推送服务只看到密文；加密房间的通知只当唤醒信号。

use super::common::*;

/// RFC 8291 第 5 节和附录 A 的测试向量：核心用的实现要能按标准加密，标准加密的（RFC 里那份固定的
/// 密文）也要解得开。Swift 通知扩展解的是同一种格式，它的单测用同一组向量。
#[test]
fn rfc_8291_vector_round_trips() {
    let plaintext = b"When I grow up, I want to be a watermelon";
    let ua_public =
        p256::PublicKey::from_sec1_bytes(&URL_SAFE_NO_PAD.decode(UA_PUBLIC).unwrap()).unwrap();
    let auth = Auth::clone_from_slice(&URL_SAFE_NO_PAD.decode(AUTH).unwrap());

    let body = web_push_native::encrypt(plaintext.to_vec(), &ua_public, &auth).unwrap();
    let secret = p256::SecretKey::from_slice(&URL_SAFE_NO_PAD.decode(UA_PRIVATE).unwrap()).unwrap();
    assert_eq!(
        web_push_native::decrypt(body, &secret, &auth).unwrap(),
        plaintext.to_vec()
    );

    let rfc = URL_SAFE_NO_PAD
        .decode(
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAm\
             S6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_\
             Qulcy4a-fN",
        )
        .unwrap();
    // 密文的 keyid 是应用服务器的公钥，收方（设备）用自己的私钥解：和上面同一把。
    assert_eq!(
        web_push_native::decrypt(rfc, &secret, &auth).unwrap(),
        plaintext.to_vec()
    );
}

#[tokio::test]
async fn a_paired_device_gets_the_body_encrypted_and_the_push_service_does_not() {
    let home = Home::start().await;

    let rejected = home
        .push
        .notify(&notification(&home.pushkey))
        .await
        .unwrap();
    assert!(rejected.is_empty());

    let received = home.service.take();
    assert_eq!(received.len(), 1);
    let push = &received[0];
    assert_eq!(push.uri, "/upWonton123?up=1");
    assert_eq!(push.headers["content-encoding"], "aes128gcm");
    assert_eq!(push.headers["ttl"], "86400");
    assert_eq!(push.headers["urgency"], "high");
    // 推送服务看到的只有密文：房间、事件、发送者、正文、类型都看不出来。
    for plaintext in [
        "!bot:wonton.localhost",
        "$reply-1",
        "@hermes",
        "Hermes",
        "Hermes 主房间",
        SECRET_BODY,
        "\"msgtype\":\"text\"",
    ] {
        assert!(
            !contains(&push.body, plaintext),
            "推送服务收到了明文 {plaintext}"
        );
    }
    assert_eq!(
        decrypt(&push.body),
        DevicePayload {
            server: home.server.to_string(),
            room_id: "!bot:wonton.localhost".into(),
            event_id: "$reply-1".into(),
            sender: Some("@hermes:wonton.localhost".into()),
            sender_display_name: Some("Hermes".into()),
            room_name: Some("Hermes 主房间".into()),
            prio: Some("high".into()),
            body: Some(SECRET_BODY.into()),
            msgtype: Some(PushMessageType::Text),
            truncated: false,
            thread_root: None,
            contact_request: None,
        },
        "设备解开后拿到正文和类型"
    );
    assert!(push.body.len() <= 4_096, "密文 {} 字节", push.body.len());
}

/// 加密房间的通知只有密文：没有正文和类型，手机取回后再解密。
#[tokio::test]
async fn an_encrypted_event_is_only_a_wake_signal() {
    let home = Home::start().await;
    let notice = notification_with(
        &home.pushkey,
        "m.room.encrypted",
        json!({"ciphertext": {"a": "aes-sha2", "body": "密文正文"}}),
    );
    home.push.notify(&notice).await.unwrap();

    let received = home.service.take();
    let plaintext = decrypt(&received[0].body);
    assert_eq!(plaintext.body, None);
    assert_eq!(plaintext.msgtype, None);
    assert!(!contains(&received[0].body, "密文正文"));
}
