use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{MemberEvent, MemberRecord, Members, MembersError, Stored};

impl Members {
    /// 读取记录；文件不存在时从空表开始。已损坏时启动失败，不覆盖。
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, MembersError> {
        Self::with_clock(path, Arc::new(system_ms))
    }

    /// 测试用：注入时钟，不 sleep 就能测过期。
    pub fn with_clock(
        path: impl Into<PathBuf>,
        now_ms: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Result<Self, MembersError> {
        let path = path.into();
        let members = match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| MembersError::Corrupt {
                path: path.clone(),
                message: e.to_string(),
            })?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Stored::default(),
            Err(source) => {
                return Err(MembersError::Io { path, source });
            }
        };
        // 广播通道的容量给排队留余地：后续任务的处理慢时丢的是最老的事件，Joined 和 Removed 都会重扫全家。
        let (events, _) = tokio::sync::broadcast::channel(64);
        Ok(Self {
            path,
            members: Mutex::new(members),
            events,
            now_ms,
        })
    }

    /// 家人事件的订阅端。
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<MemberEvent> {
        self.events.subscribe()
    }

    pub(super) fn update(
        &self,
        username: &str,
        change: impl FnOnce(&mut MemberRecord) -> Result<(), MembersError>,
    ) -> Result<MemberRecord, MembersError> {
        let mut members = self.lock();
        let mut next = members.clone();
        let Some(record) = next.members.iter_mut().find(|m| m.username == username) else {
            return Err(MembersError::NotFound(username.to_owned()));
        };
        change(record)?;
        // 先复制要返回的记录，可变借用就此结束，整份快照才能克隆出来。
        let updated = next
            .members
            .iter()
            .find(|m| m.username == username)
            .cloned()
            .expect("update 找到了这条记录");
        self.commit(&mut members, next)?;
        Ok(updated)
    }

    pub(super) fn save(
        &self,
        members: &mut Stored,
        record: MemberRecord,
    ) -> Result<(), MembersError> {
        let mut next = members.clone();
        next.members.push(record);
        self.commit(members, next)
    }

    pub(super) fn commit(&self, stored: &mut Stored, next: Stored) -> Result<(), MembersError> {
        write_record(&self.path, &next)?;
        *stored = next;
        Ok(())
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Stored> {
        self.members.lock().expect("家人记录锁中毒")
    }
}

fn system_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// 先写临时文件再改名：写到一半掉电时，下次启动不会读到半个记录。文件权限 0600：记录里没有码的原文，
/// 但家人名单是隐私。
fn write_record(path: &std::path::Path, stored: &Stored) -> Result<(), MembersError> {
    let io = |source| MembersError::Io {
        path: path.to_owned(),
        source,
    };
    let text = serde_json::to_string_pretty(stored).map_err(|e| MembersError::Corrupt {
        path: path.to_owned(),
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
