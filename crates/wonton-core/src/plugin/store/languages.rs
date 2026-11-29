use std::collections::BTreeMap;
use std::path::Path;

use super::super::languages::Languages;
use super::paths::people_languages_file;
use super::{Store, read_json};

/// 后台自己写给人看的文字（核心升级的检查和更新器，ADR-0043）按主人的语言写：那些路径上没有
/// PluginManager，按数据目录直接读。读不到时按英文，App 下一次管理请求会把它写上。
pub fn read_owner_languages(data_dir: &Path) -> Languages {
    let header = crate::owner::recorded_name(&data_dir.join("core"))
        .and_then(|owner| read_person_languages(data_dir, &owner));
    Languages::from_header(header.as_deref())
}

/// 某人最近一次请求的 `Accept-Language` 原文；没有记录时为空。
pub fn read_person_languages(data_dir: &Path, username: &str) -> Option<String> {
    read_person_languages_at(&people_languages_file(data_dir), username)
}

fn read_person_languages_at(file: &Path, username: &str) -> Option<String> {
    read_people_languages(file).get(username).cloned()
}

/// 整份“用户名 → 语言”表；文件不在时为空表，读不了或坏了时也为空表，但打一条日志，不静默。
pub fn read_people_languages(file: &Path) -> BTreeMap<String, String> {
    match read_json(file) {
        Ok(people) => people.unwrap_or_default(),
        Err(error) => {
            tracing::warn!(%error, path = %file.display(), "每个人的语言读不出来，按没有记录处理");
            BTreeMap::new()
        }
    }
}

impl Store {
    /// 主人的语言，读失败时按默认语言（存储层没有请求头；ADR-0043 的后台路径）。
    pub(super) fn owner_langs(&self) -> Languages {
        let header = self
            .dir
            .parent()
            .and_then(crate::owner::recorded_name)
            .and_then(|owner| read_person_languages_at(&self.people_languages(), &owner));
        Languages::from_header(header.as_deref())
    }
}
