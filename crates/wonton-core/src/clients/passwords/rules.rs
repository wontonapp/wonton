//! 记录的 ID 和口令值的生成规则。

use super::Record;

pub(super) const TOKEN_ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

pub(super) fn next_id(records: &[Record]) -> String {
    let mut number = records.len() + 1;
    loop {
        let id = format!("pw-{number}");
        if !records.iter().any(|record| record.id == id) {
            return id;
        }
        number += 1;
    }
}

/// 新密码值：128 位随机数的小写 base32。
pub(crate) fn random_value() -> String {
    random_base32()
}

pub(super) fn random_base32() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("OS randomness unavailable");
    let mut output = String::with_capacity(26);
    let mut buffer = 0u32;
    let mut bits = 0u8;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            output.push(TOKEN_ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits != 0 {
        output.push(TOKEN_ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    output
}
