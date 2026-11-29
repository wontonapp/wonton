use wonton_protocol::{
    MemberStatus, OwnerProfileUpdate, ProfileProblem, check_display_name, check_email_change,
    normalized_email,
};

use super::{MemberRecord, Members, MembersError};

#[cfg(test)]
use super::MemberEvent;

fn invalid(problem: ProfileProblem) -> MembersError {
    MembersError::Invalid(problem.to_string())
}
impl Members {
    /// 记下一个“已邀请”的家人。用户名的查重由调用方做完，这里只拦记录里已经有的。
    pub fn invite(&self, record: MemberRecord) -> Result<MemberRecord, MembersError> {
        let mut members = self.lock();
        if members
            .members
            .iter()
            .any(|m| m.username == record.username)
        {
            return Err(MembersError::NotFound(record.username));
        }
        let record = MemberRecord {
            status: MemberStatus::Invited,
            ..record
        };
        self.save(&mut members, record.clone())?;
        Ok(record)
    }

    /// 主人给别人换角色（`roles.json` 的 ID）。角色在不在由调用方先查。
    pub fn set_role(&self, username: &str, role_id: &str) -> Result<MemberRecord, MembersError> {
        let mut stored = self.lock();
        let mut next = stored.clone();
        let record = next
            .members
            .iter_mut()
            .find(|member| member.username == username)
            .ok_or_else(|| MembersError::NotFound(username.to_owned()))?;
        if record.status == MemberStatus::Removed {
            return Err(MembersError::Removed(username.to_owned()));
        }
        record.role_id = role_id.to_owned();
        let record = record.clone();
        for join in &mut next.joins {
            if join.request.username == username {
                join.request.role_id = role_id.to_owned();
            }
        }
        self.commit(&mut stored, next)?;
        Ok(record)
    }

    /// 家人改自己的资料，规则同 ADR-0030（[`crate::owner`] 的检查）：名字必填，邮箱填过以后只能改，不能清空。
    /// 已移除的家人不能再改：记录留着只是为了占住用户名。
    pub fn update_profile(
        &self,
        username: &str,
        update: &OwnerProfileUpdate,
    ) -> Result<MemberRecord, MembersError> {
        let previous = self
            .get(username)
            .ok_or_else(|| MembersError::NotFound(username.to_owned()))?;
        if previous.status == MemberStatus::Removed {
            return Err(MembersError::Removed(username.to_owned()));
        }
        let display_name = update.display_name.trim();
        let email = normalized_email(update.email.as_deref());
        check_display_name(display_name).map_err(invalid)?;
        check_email_change(previous.email.as_deref(), email).map_err(invalid)?;
        self.update(username, |record| {
            // 改动和查重在同一把锁里：写盘前别人的修改进不来。
            check_email_change(record.email.as_deref(), email).map_err(invalid)?;
            record.display_name = display_name.to_owned();
            record.email = email.map(str::to_owned);
            Ok(())
        })
    }

    /// 测试夹具跳过真实配对；生产只能批准加入请求。
    #[cfg(test)]
    pub(crate) fn mark_joined(&self, username: &str) -> Result<bool, MembersError> {
        let mut joined = false;
        self.update(username, |record| {
            if record.status == MemberStatus::Invited {
                record.status = MemberStatus::Joined;
                joined = true;
            }
            Ok(())
        })?;
        if joined {
            tracing::info!(member = %username, "家人已加入");
            if self
                .events
                .send(MemberEvent::Joined {
                    username: username.to_owned(),
                })
                .is_err()
            {
                tracing::debug!(member = %username, "Joined 事件还没有订阅者");
            }
        }
        Ok(joined)
    }
}
