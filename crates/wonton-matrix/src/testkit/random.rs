//! 测试用的随机用户名和字节。

/// 每次运行都不同的用户名，测试之间、多次运行之间互不干扰。
pub fn unique(prefix: &str) -> String {
    format!("{prefix}-{}", random_hex(4))
}

pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut bytes = vec![0; len];
    aws_lc_rs::rand::fill(&mut bytes).expect("生成随机数");
    bytes
}

pub fn random_hex(len: usize) -> String {
    random_bytes(len)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
