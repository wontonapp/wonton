//! Compose 权限校验的错误。

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceError {
    pub service: String,
    pub message: String,
}

impl ServiceError {
    pub(super) fn new(service: &str, message: impl Into<String>) -> Self {
        Self {
            service: service.to_owned(),
            message: message.into(),
        }
    }
}
