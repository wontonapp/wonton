//! 记录的读写：整份 JSON 重写，先写 `.tmp` 再改名，权限 0600。打开时自检，坏了就别启动。

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use super::templates::seeded;
use super::{MAX_ROLES, RoleRecord, Roles, RolesError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Stored {
    pub(super) roles: Vec<RoleRecord>,
    /// 别的管理员发邀请时新人拿的角色（[`RoleRecord::id`]）。
    pub(super) default_invite_role: String,
}

impl Roles {
    /// 读取记录；文件不存在时从四个模板开始。已损坏时启动失败，不覆盖。
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, RolesError> {
        let path = path.into();
        let stored = match fs::read_to_string(&path) {
            Ok(text) => {
                let stored: Stored =
                    serde_json::from_str(&text).map_err(|e| RolesError::Corrupt {
                        path: path.clone(),
                        message: e.to_string(),
                    })?;
                validate(&path, &stored)?;
                stored
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => seeded(),
            Err(source) => return Err(RolesError::Io { path, source }),
        };
        Ok(Self {
            path: Some(path),
            state: Mutex::new(stored),
        })
    }

    /// 只有模板、改动不落盘的一份：网关自己没接上角色记录时用它（测试和最小装配）。
    pub fn initial() -> Self {
        Self {
            path: None,
            state: Mutex::new(seeded()),
        }
    }

    pub(super) fn commit(
        &self,
        stored: &mut Stored,
        roles: Vec<RoleRecord>,
    ) -> Result<(), RolesError> {
        let previous = std::mem::replace(&mut stored.roles, roles);
        let state = stored.clone();
        if let Err(e) = self.save(&state) {
            stored.roles = previous;
            return Err(e);
        }
        Ok(())
    }

    pub(super) fn save(&self, state: &Stored) -> Result<(), RolesError> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let io = |source| RolesError::Io {
            path: path.clone(),
            source,
        };
        let text = serde_json::to_string_pretty(state).map_err(|e| RolesError::Corrupt {
            path: path.clone(),
            message: e.to_string(),
        })?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(io)?;
        }
        let tmp = path.with_extension("json.tmp");
        {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)
                .map_err(io)?;
            file.write_all(text.as_bytes()).map_err(io)?;
            file.sync_all().map_err(io)?;
        }
        fs::rename(&tmp, path).map_err(io)?;
        fs::File::open(path)
            .and_then(|file| file.set_permissions(fs::Permissions::from_mode(0o600)))
            .map_err(io)?;
        Ok(())
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Stored> {
        self.state.lock().expect("角色记录锁中毒")
    }
}

/// 读回来的记录自检：ID 不重复、默认角色在、个数没超上限。坏在这里就别启动，免得带病运行。
fn validate(path: &std::path::Path, stored: &Stored) -> Result<(), RolesError> {
    let corrupt = |message: String| RolesError::Corrupt {
        path: path.to_owned(),
        message,
    };
    if stored.roles.len() > MAX_ROLES {
        return Err(corrupt(format!("角色超过 {MAX_ROLES} 个")));
    }
    for (index, role) in stored.roles.iter().enumerate() {
        if role.id.is_empty() {
            return Err(corrupt("有角色没有 ID".to_owned()));
        }
        if stored.roles[index + 1..].iter().any(|r| r.id == role.id) {
            return Err(corrupt(format!("角色 ID 重复：{}", role.id)));
        }
    }
    if !stored
        .roles
        .iter()
        .any(|r| r.id == stored.default_invite_role)
    {
        return Err(corrupt(format!(
            "默认邀请角色 {} 不在记录里",
            stored.default_invite_role
        )));
    }
    Ok(())
}
