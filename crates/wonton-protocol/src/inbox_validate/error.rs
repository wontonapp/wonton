/// 一个字段不合法。
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InboxInvalid {
    #[error("缺少 {field}")]
    Missing { field: String },
    #[error("{field} 太长（{actual} 字 > {max}）")]
    TooLong {
        field: String,
        actual: usize,
        max: usize,
    },
    #[error("{field} 太多（{actual} > {max}）")]
    TooMany {
        field: String,
        actual: usize,
        max: usize,
    },
    #[error("{field} 太少（{actual} < {min}）")]
    TooFew {
        field: String,
        actual: usize,
        min: usize,
    },
    #[error("{field}={value:?} 不合法：{reason}")]
    Invalid {
        field: String,
        value: String,
        reason: String,
    },
    #[error("{field} 里的 {id:?} 重复")]
    Duplicate { field: String, id: String },
    #[error("{field} 和条目类型不一致")]
    Mismatch { field: String },
}

impl InboxInvalid {
    #[must_use]
    pub fn field(&self) -> &str {
        match self {
            Self::Missing { field }
            | Self::TooLong { field, .. }
            | Self::TooMany { field, .. }
            | Self::TooFew { field, .. }
            | Self::Invalid { field, .. }
            | Self::Duplicate { field, .. }
            | Self::Mismatch { field } => field,
        }
    }
}

pub(super) fn long(field: &str, value: &str, max: usize) -> Result<(), InboxInvalid> {
    let actual = value.chars().count();
    if actual > max {
        return Err(InboxInvalid::TooLong {
            field: field.to_owned(),
            actual,
            max,
        });
    }
    Ok(())
}

pub(super) fn present(field: &str, value: &str) -> Result<(), InboxInvalid> {
    if value.trim().is_empty() {
        return Err(InboxInvalid::Missing {
            field: field.to_owned(),
        });
    }
    Ok(())
}

pub(super) fn many(field: &str, count: usize, max: usize) -> Result<(), InboxInvalid> {
    if count > max {
        return Err(InboxInvalid::TooMany {
            field: field.to_owned(),
            actual: count,
            max,
        });
    }
    Ok(())
}

pub(super) struct Invalid;

impl Invalid {
    pub(super) fn field(field: &str, reason: &str) -> InboxInvalid {
        InboxInvalid::Invalid {
            field: field.to_owned(),
            value: String::new(),
            reason: reason.to_owned(),
        }
    }
}
