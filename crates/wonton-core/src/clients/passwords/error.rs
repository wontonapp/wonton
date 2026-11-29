//! 口令存储的错误。

#[derive(Debug, thiserror::Error)]
pub enum PasswordError {
    #[error("read or write client password storage failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("client password storage is corrupt: {0}")]
    Corrupt(String),
    #[error("client password was not found")]
    NotFound,
    #[error("client password label is invalid")]
    InvalidLabel,
}
