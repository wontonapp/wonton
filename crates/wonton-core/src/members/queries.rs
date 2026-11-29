use wonton_protocol::MemberStatus;

use super::{MemberRecord, Members};

impl Members {
    pub fn list(&self) -> Vec<MemberRecord> {
        let mut members = self.lock().members.clone();
        members.sort_by(|a, b| a.username.cmp(&b.username));
        members
    }

    pub fn get(&self, username: &str) -> Option<MemberRecord> {
        self.lock()
            .members
            .iter()
            .find(|m| m.username == username)
            .cloned()
    }

    /// 这个用户名是不是任何一条家人记录（包括已移除的）。
    pub fn taken(&self, username: &str) -> bool {
        self.lock().members.iter().any(|m| m.username == username)
    }

    pub(crate) fn count_role(&self, role_id: &str) -> usize {
        self.lock()
            .members
            .iter()
            .filter(|member| member.status != MemberStatus::Removed && member.role_id == role_id)
            .count()
    }
}
