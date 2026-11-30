//! 文件编号的编码、校验和链接格式。

use super::*;

/// 契约：编号是 RFC 4648 的小写 base32，向量由 Python 的 `base64.b32encode` 算出。
#[test]
fn file_id_encodes_128_bits_as_lowercase_base32() {
    let bytes: [u8; 16] = std::array::from_fn(|index| index as u8);
    assert_eq!(FileId::from_bytes(bytes).as_str(), ID);
    assert_eq!(FileId::from_bytes([0xff; 16]).as_str(), OTHER_ID);
    assert_eq!(FileId::from_bytes([0; 16]).as_str(), "a".repeat(26));
}

/// 契约：链接只有 `wonton://file/<编号>` 这一段。聊天记录里存的就是它，改了旧消息就认不出来了。
#[test]
fn link_format_is_stable() {
    assert_eq!(id().link(), format!("wonton://file/{ID}"));
    assert_eq!(FileId::from_link(&id().link()), Some(id()));
    for bad in [
        ID.to_owned(),
        format!("wonton://file/{ID} "),
        format!(" wonton://file/{ID}"),
        format!("wonton://file/{ID}/"),
        format!("WONTON://file/{ID}"),
        format!("wonton://files/{ID}"),
    ] {
        assert_eq!(FileId::from_link(&bad), None, "{bad}");
    }
}

/// 编号会拼进 URL 路径，从 JSON 和字符串来的都要校验。
#[test]
fn file_id_rejects_anything_but_26_base32_characters() {
    for bad in [
        String::new(),
        "a".repeat(25),
        "a".repeat(27),
        ID.to_uppercase(),
        format!("{}1", "a".repeat(25)),
        format!("{}/", "a".repeat(25)),
        "../../../../../etc/passwd/".to_owned(),
        "编号".repeat(13),
    ] {
        assert_eq!(bad.parse::<FileId>(), Err(InvalidFileId), "{bad}");
        assert!(serde_json::from_value::<FileId>(json!(bad)).is_err());
    }
    assert_eq!(serde_json::to_value(id()).unwrap(), json!(ID));
    assert_eq!(serde_json::from_value::<FileId>(json!(ID)).unwrap(), id());
}
