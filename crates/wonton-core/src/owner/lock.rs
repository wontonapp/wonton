use std::path::Path;

use super::DEFAULT_USERNAME;
use super::LockError;
use super::names::check_not_reserved;
use super::record::{RECORD, Record, read_record, write_record};

/// 定下主人的用户名：有记录时以记录为准，`configured` 和它不一致就报错；没有记录时取 `configured`（没配时是
/// [`DEFAULT_USERNAME`]）并记下来。`configured` 已经过 [`check_username`](super::names::check_username)。
pub fn lock_username(state_dir: &Path, configured: Option<&str>) -> Result<String, LockError> {
    if let Some(recorded) = recorded_username(state_dir, configured)? {
        return Ok(recorded);
    }
    let username = configured.unwrap_or(DEFAULT_USERNAME);
    check_not_reserved(username).map_err(LockError::Reserved)?;
    let record = Record {
        username: username.to_owned(),
        display_name: None,
        email: None,
    };
    write_record(state_dir, &record).map_err(|source| LockError::Write {
        path: state_dir.join(RECORD),
        source,
    })?;
    Ok(username.to_owned())
}

/// [`lock_username`] 的只读版本，什么也不写：安装脚本启动容器前用它当场报错。
pub fn check_before_install(state_dir: &Path, configured: Option<&str>) -> Result<(), LockError> {
    if recorded_username(state_dir, configured)?.is_none()
        && let Some(name) = configured
    {
        check_not_reserved(name).map_err(LockError::Reserved)?;
    }
    Ok(())
}

/// 有记录时返回它，`configured` 和它不一致就报错。
fn recorded_username(
    state_dir: &Path,
    configured: Option<&str>,
) -> Result<Option<String>, LockError> {
    let Some(record) = read_record(state_dir)? else {
        return Ok(None);
    };
    match configured {
        Some(configured) if configured != record.username => Err(LockError::Mismatch {
            configured: configured.to_owned(),
            recorded: record.username,
            path: state_dir.join(RECORD),
        }),
        _ => Ok(Some(record.username)),
    }
}

/// 记下的主人用户名；没有记录或读不了时为空。只读，不检查 `WONTON_OWNER_NAME`，给后端没有身份的路径用
/// （比如按数据目录找主人的语言）。
pub fn recorded_name(state_dir: &Path) -> Option<String> {
    match read_record(state_dir) {
        Ok(record) => record.map(|r| r.username),
        Err(error) => {
            tracing::warn!(%error, "读不出主人记录，按没有用户名的路径处理");
            None
        }
    }
}
