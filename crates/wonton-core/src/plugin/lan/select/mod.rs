//! 端口开在哪些地址上（ADR-0019 的“端口开在核心自动选出的一个局域网地址上”）。纯函数：输入是检测到的宿主网络
//! （[`super::probe`]）、Docker 的网桥和主人的选择，输出是地址或者选不出的原因。

mod check;
mod classify;
mod resolve;
#[cfg(test)]
mod tests;
mod types;

pub use check::check_choice;
pub use classify::classify;
pub use resolve::{announced, resolve};
pub use types::{Bound, Candidate, DockerBridges, Host, Kind, Plan, Problem};
