//! 错误转换和错误信息里的输出截尾。

use bollard::errors::Error as BollardError;

use super::super::host::HostError;

/// 错误信息里只留输出的最后这么多字节。
const OUTPUT_TAIL: usize = 4 << 10;

pub(super) fn failed(message: String) -> HostError {
    HostError::Failed(message)
}

pub(super) fn engine_error(e: crate::plugin::docker::EngineError) -> HostError {
    match e {
        crate::plugin::docker::EngineError::NotFound(m) => HostError::NotFound(m),
        other => HostError::Failed(other.to_string()),
    }
}

pub(super) fn bollard_message(e: BollardError) -> String {
    match e {
        BollardError::DockerResponseServerError { message, .. }
        | BollardError::DockerStreamError { error: message } => message,
        other => other.to_string(),
    }
}

/// 字符串末尾最多 [`OUTPUT_TAIL`] 字节，不切开字符。
pub(super) fn tail(text: &str) -> &str {
    let mut start = text.len().saturating_sub(OUTPUT_TAIL);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}
