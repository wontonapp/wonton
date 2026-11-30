//! 角色记录的查询和增删改。ID 由核心分配；名字查重不分大小写。

use wonton_protocol::{RoleDraft, check_display_name};

use super::{MAX_ROLES, RoleRecord, Roles, RolesError};

impl Roles {
    /// 全部角色，按记录顺序（模板在前）。
    pub fn list(&self) -> Vec<RoleRecord> {
        self.lock().roles.clone()
    }

    pub fn get(&self, id: &str) -> Option<RoleRecord> {
        self.lock().roles.iter().find(|r| r.id == id).cloned()
    }

    pub fn default_invite_role(&self) -> String {
        self.lock().default_invite_role.clone()
    }

    /// 新建一个角色；ID 由核心分配，从 `role1` 起取最小的空号。
    pub fn create(&self, draft: &RoleDraft) -> Result<RoleRecord, RolesError> {
        let name = checked_name(&draft.name)?;
        let mut stored = self.lock();
        let mut roles = stored.roles.clone();
        if roles
            .iter()
            .any(|r| r.name.trim().eq_ignore_ascii_case(&name))
        {
            return Err(RolesError::DuplicateName(name));
        }
        if roles.len() >= MAX_ROLES {
            return Err(RolesError::TooMany);
        }
        let id = (1..)
            .map(|n| format!("role{n}"))
            .find(|id| !roles.iter().any(|r| &r.id == id))
            .expect("角色数有上限，空号总能找到");
        let record = RoleRecord {
            id,
            name,
            template: None,
            permissions: draft.permissions.clone(),
        };
        roles.push(record.clone());
        self.commit(&mut stored, roles)?;
        Ok(record)
    }

    /// 改名、改权限；模板标记和 ID 不变。
    pub fn update(&self, id: &str, draft: &RoleDraft) -> Result<RoleRecord, RolesError> {
        let name = checked_name(&draft.name)?;
        let mut stored = self.lock();
        let mut roles = stored.roles.clone();
        let Some(index) = roles.iter().position(|r| r.id == id) else {
            return Err(RolesError::NotFound(id.to_owned()));
        };
        if roles
            .iter()
            .enumerate()
            .any(|(i, r)| i != index && r.name.trim().eq_ignore_ascii_case(&name))
        {
            return Err(RolesError::DuplicateName(name));
        }
        roles[index].name = name;
        roles[index].permissions = draft.permissions.clone();
        let record = roles[index].clone();
        self.commit(&mut stored, roles)?;
        Ok(record)
    }

    /// 删一个角色。还有人在用、或者是默认邀请角色时拒绝；用的人数由调用方按当前记录算好传进来。
    pub fn delete(&self, id: &str, people: u32) -> Result<(), RolesError> {
        let mut stored = self.lock();
        if stored.default_invite_role == id {
            return Err(RolesError::DefaultRole);
        }
        if people > 0 {
            return Err(RolesError::InUse(id.to_owned()));
        }
        let mut roles = stored.roles.clone();
        let Some(index) = roles.iter().position(|r| r.id == id) else {
            return Err(RolesError::NotFound(id.to_owned()));
        };
        roles.remove(index);
        self.commit(&mut stored, roles)
    }

    /// 换默认邀请角色。
    pub fn set_default(&self, id: &str) -> Result<(), RolesError> {
        let mut stored = self.lock();
        if !stored.roles.iter().any(|r| r.id == id) {
            return Err(RolesError::NotFound(id.to_owned()));
        }
        let previous = std::mem::replace(&mut stored.default_invite_role, id.to_owned());
        let state = stored.clone();
        if let Err(e) = self.save(&state) {
            stored.default_invite_role = previous;
            return Err(e);
        }
        Ok(())
    }
}

/// 名字去掉首尾空白后按资料的规则查：不能空、不超过 64 个字、不带控制字符。
fn checked_name(name: &str) -> Result<String, RolesError> {
    let name = name.trim();
    check_display_name(name).map_err(|problem| RolesError::Invalid(problem.to_string()))?;
    Ok(name.to_owned())
}
