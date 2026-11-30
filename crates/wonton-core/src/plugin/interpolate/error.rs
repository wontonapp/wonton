//! 插值错误的显示，以及出错字符串在清单里的字段路径。

use std::fmt;

use super::{InterpolateError, SyntaxError};

impl InterpolateError {
    /// 因为这个变量没有注入而失败时，变量的名字。
    pub fn variable(&self) -> Option<&str> {
        match self {
            Self::Missing { name, .. } | Self::Required { name, .. } => Some(name),
            Self::Syntax { .. } => None,
        }
    }

    /// 报错的字符串在哪个字段里，错误就定位到哪：路径只在最深处补这一次，往上冒泡不再改。
    pub(super) fn with_path(self, path: &str) -> Self {
        match self {
            Self::Missing { name, .. } => Self::Missing {
                name,
                path: path.to_owned(),
            },
            Self::Required { name, message, .. } => Self::Required {
                name,
                message,
                path: path.to_owned(),
            },
            Self::Syntax { err, .. } => Self::Syntax {
                err,
                path: path.to_owned(),
            },
        }
    }
}

impl fmt::Display for InterpolateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (path, message) = match self {
            Self::Missing { name, path } => (
                path,
                format!("变量 `{name}` 未定义（插件是否声明了对应的权限或网页入口？）"),
            ),
            Self::Required {
                name,
                message,
                path,
            } => (path, format!("变量 `{name}` 是必填项：{message}")),
            Self::Syntax { err, path } => (path, err.to_string()),
        };
        if path.is_empty() {
            f.write_str(&message)
        } else {
            write!(f, "{path}：{message}")
        }
    }
}

impl std::error::Error for InterpolateError {}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "第 {} 个字符附近插值格式不合法：`{}`",
            self.offset + 1,
            self.snippet
        )?;
        if self.shell_dollar {
            f.write_str("；要原样写 $ 时写成 $$")?;
        }
        Ok(())
    }
}
