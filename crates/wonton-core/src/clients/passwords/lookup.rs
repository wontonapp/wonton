//! 按（插件，密码 ID）找记录与当前时间。

use super::{File, PasswordError, Record};

pub(super) fn find<'a>(
    state: &'a File,
    plugin: &str,
    id: &str,
) -> Result<&'a Record, PasswordError> {
    state
        .plugins
        .get(plugin)
        .and_then(|records| records.iter().find(|record| record.id == id))
        .ok_or(PasswordError::NotFound)
}

pub(super) fn find_mut<'a>(
    state: &'a mut File,
    plugin: &str,
    id: &str,
) -> Result<&'a mut Record, PasswordError> {
    state
        .plugins
        .get_mut(plugin)
        .and_then(|records| records.iter_mut().find(|record| record.id == id))
        .ok_or(PasswordError::NotFound)
}

pub(super) fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64)
}
