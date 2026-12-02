use wonton_protocol::Gate;

use super::super::Gateway;
use super::super::Person;
use super::store::Outcome;
use crate::matrix::invite_filter::ExactUserId;

/// 批准之后的落账：在锁里重看这个成员，还受限才记名单。
pub(super) async fn approve(gateway: &Gateway, target: &str, requester: &ExactUserId) -> Outcome {
    let _sync = gateway.member_sync.lock().await;
    let Some(record) = gateway
        .members
        .get(target)
        .filter(|member| member.status != wonton_protocol::MemberStatus::Removed)
    else {
        return Outcome::Changed;
    };
    match gateway.permissions(&Person::member(target)).add_friends {
        // 等的时候角色放开了就不用再记名单；收成不能加好友的，这次批了也没用。
        Gate::Allow => return Outcome::Open,
        Gate::Deny | Gate::Other => return Outcome::Changed,
        Gate::AskAdmin => {}
    }
    let Some(matrix) = gateway.matrix.as_deref() else {
        return Outcome::Unavailable("没有接上 Matrix".to_owned());
    };
    match matrix
        .allow_invitees(&record.username, std::slice::from_ref(requester))
        .await
    {
        Ok(()) => Outcome::Approved,
        Err(error) => Outcome::Unavailable(format!("没能记下这个人：{error}")),
    }
}
