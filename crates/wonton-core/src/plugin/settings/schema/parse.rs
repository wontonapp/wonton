//! 设置 Schema：解码、根、属性、类型和选项的解析，入口是 [`parse`]。

mod choice;
mod document;
mod field;
mod kind;
mod root;

pub(in crate::plugin::settings) use document::parse;
