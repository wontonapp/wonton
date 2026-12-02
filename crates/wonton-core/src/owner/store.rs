use std::path::Path;
use std::sync::{Arc, RwLock};

use wonton_protocol::{
    OwnerProfile, OwnerProfileUpdate, ProfileProblem, check_display_name, check_email_change,
    normalized_email,
};

use super::record::{RECORD, Record, read_record, write_record};
use super::{LockError, Owner, OwnerStore, ProfileError};

fn invalid(problem: ProfileProblem) -> ProfileError {
    ProfileError::Invalid(problem.to_string())
}

impl OwnerStore {
    /// 读 [`lock_username`](super::lock_username) 记下的身份。
    pub fn open(state_dir: &Path) -> Result<Arc<Self>, LockError> {
        let record = read_record(state_dir)?.ok_or_else(|| LockError::Unreadable {
            path: state_dir.join(RECORD),
            message: "文件不在".to_owned(),
        })?;
        Ok(Arc::new(Self {
            state_dir: state_dir.to_owned(),
            username: record.username,
            profile: RwLock::new((record.display_name, record.email)),
        }))
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn owner(&self) -> Owner {
        let profile = self.profile.read().expect("身份记录锁中毒");
        Owner {
            username: self.username.clone(),
            display_name: profile.0.clone().unwrap_or_else(|| self.username.clone()),
            email: profile.1.clone(),
        }
    }

    pub fn email(&self) -> Option<String> {
        self.profile.read().expect("身份记录锁中毒").1.clone()
    }

    pub fn profile(&self) -> OwnerProfile {
        let profile = self.profile.read().expect("身份记录锁中毒");
        OwnerProfile {
            username: self.username.clone(),
            display_name: profile.0.clone(),
            email: profile.1.clone(),
        }
    }

    /// 校验、写盘、再换内存里的值：写不进去时还是原来的身份。
    pub fn update(&self, update: &OwnerProfileUpdate) -> Result<OwnerProfile, ProfileError> {
        let display_name = update.display_name.trim();
        let email = normalized_email(update.email.as_deref());
        check_display_name(display_name).map_err(invalid)?;
        let mut profile = self.profile.write().expect("身份记录锁中毒");
        check_email_change(profile.1.as_deref(), email).map_err(invalid)?;
        let record = Record {
            username: self.username.clone(),
            display_name: Some(display_name.to_owned()),
            email: email.map(str::to_owned),
        };
        write_record(&self.state_dir, &record).map_err(|source| ProfileError::Write {
            path: self.state_dir.join(RECORD),
            source,
        })?;
        *profile = (record.display_name, record.email);
        drop(profile);
        Ok(self.profile())
    }

    /// 测试用：`dir` 下一份写好的身份。
    #[cfg(test)]
    pub(crate) fn for_test(dir: &Path, owner: &Owner) -> Arc<Self> {
        let state_dir = dir.join("owner-record");
        let record = Record {
            username: owner.username.clone(),
            display_name: Some(owner.display_name.clone()),
            email: owner.email.clone(),
        };
        write_record(&state_dir, &record).unwrap();
        Self::open(&state_dir).unwrap()
    }
}
