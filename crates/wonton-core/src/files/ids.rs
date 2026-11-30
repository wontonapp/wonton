use iroh::EndpointId;
use wonton_protocol::FileId;

/// 新的上传编号。网关在转发创建请求之前就定好，tusd 回 500、可能不回 `Location` 时也知道是哪个上传。
pub fn new_upload_id() -> FileId {
    new_id()
}

/// 128 位随机数：编号不可猜全靠它。
pub(super) fn new_id() -> FileId {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("操作系统随机数源不可用");
    FileId::from_bytes(bytes)
}

/// 审计里的设备：完整的 endpoint ID。
pub fn device_label(device: &EndpointId) -> String {
    device.to_string()
}
