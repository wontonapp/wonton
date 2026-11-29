//! 能力依赖在安装、启动、恢复和提示里走的那几段：安装前准备连接、提供方装上后的恢复、
//! 使用方连接的重建、启动必需的提供方，以及状态与提示文本。

mod hints;
mod prepare;
mod rebuild;
mod recover;
mod start;
