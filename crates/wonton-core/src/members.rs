//! 成员和加入请求（ADR-0088）：记录在 `core/members.json`，整份重写，0600，启动时读回。
//! 已移除的成员留在表里，用户名不再分配。邀请码只存 SHA-256；请求绑定设备 endpoint，批准后的同设备重试到期前有效。
//! 换码不删已提交的请求，旧码只不能再发起新的加入。

mod join_requests;
mod lifecycle;
mod pairing;
mod profiles;
mod queries;
mod store;
mod types;
mod usernames;

pub use join_requests::JoinCheck;
pub(crate) use types::Stored;
pub use types::{IssuedCode, MemberEvent, MemberRecord, Members, MembersError};
pub use usernames::{family_username, username_candidate};

#[cfg(test)]
#[path = "members_core_tests.rs"]
mod members_core_tests;

#[cfg(test)]
#[path = "members_join_tests.rs"]
mod members_join_tests;
