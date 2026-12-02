use std::fs;
use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};
use wonton_protocol::{check_display_name, check_email};

use super::LockError;
use super::names::check_username;

pub(super) const RECORD: &str = "owner.json";

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Record {
    pub(super) username: String,
    pub(super) display_name: Option<String>,
    pub(super) email: Option<String>,
}

impl Record {
    pub(super) fn check(&self) -> Result<(), String> {
        check_username(&self.username)?;
        if let Some(name) = &self.display_name {
            check_display_name(name).map_err(|problem| problem.to_string())?;
        }
        if let Some(email) = &self.email {
            check_email(email).map_err(|problem| problem.to_string())?;
        }
        Ok(())
    }
}

pub(super) fn read_record(state_dir: &Path) -> Result<Option<Record>, LockError> {
    let path = state_dir.join(RECORD);
    let unreadable = |message: String| LockError::Unreadable {
        path: path.clone(),
        message,
    };
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(unreadable(e.to_string())),
    };
    let record: Record = serde_json::from_str(&text).map_err(|e| unreadable(e.to_string()))?;
    record.check().map_err(unreadable)?;
    Ok(Some(record))
}

/// 先写临时文件再改名：写到一半掉电时，下次启动不会读到半个记录。
pub(super) fn write_record(state_dir: &Path, record: &Record) -> std::io::Result<()> {
    fs::create_dir_all(state_dir)?;
    let text = serde_json::to_string(record).map_err(std::io::Error::other)?;
    let tmp = state_dir.join(format!("{RECORD}.tmp"));
    let mut file = fs::File::create(&tmp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&tmp, state_dir.join(RECORD))?;
    fs::File::open(state_dir)?.sync_all()
}
