//! 设置 Schema 的解析和子集校验（ADR-0077）：只收画得出原生控件的写法，超出子集报 `settings_schema_invalid`。
//!
//! 这里只做结构，不看具体值；值由 [`super::value`] 校验。标题和说明按请求语言选好，选项和顺序照包里的 Schema。

mod defaults;
mod parse;
mod problems;
mod types;

pub(in crate::plugin::settings) use parse::parse;
pub(crate) use types::{Field, Kind, Schema};
