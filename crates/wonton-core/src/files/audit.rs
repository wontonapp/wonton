use serde::Serialize;

use super::Files;

/// 审计的结果：文件删了，目录没能确认落盘，断电后可能回来。
pub const DELETED_UNSYNCED: &str = "ok_unsynced";

/// 审计日志的一行（`core/audit.jsonl`）。
#[derive(Debug, Serialize)]
pub struct FileEvent<'a> {
    pub event: &'static str,
    pub device: String,
    pub file: &'a str,
    /// 下载的字节范围。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    /// 授权时加进范围的 Bot。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bots: Option<&'a [String]>,
    /// `ok`、[`DELETED_UNSYNCED`] 或者失败的类别。
    pub outcome: &'a str,
}

impl Files {
    pub fn audit(&self, event: &FileEvent<'_>) {
        self.audit.record(event);
    }
}
