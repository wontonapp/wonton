use wonton_protocol::{FileFailure, FileId};

use super::Files;
use super::error::Failure;
use super::record::{Accessor, FileRecord, Lookup};
use crate::l10n;
use crate::plugin::languages::Languages;
use crate::plugin::manager::now_secs;

impl Files {
    /// 查编号并核对访问范围，见模块说明里的表。分享进房间的文件（`rooms`），主人和当前还在房间里的家人也能看：
    /// 房间成员向 Matrix 核对；核对不到时如实报错，不默认放行。
    pub async fn authorize(
        &self,
        id: &FileId,
        who: &Accessor,
        langs: &Languages,
    ) -> Result<FileRecord, Failure> {
        self.host.check_person(who)?;
        let bot = matches!(who, Accessor::Bot(_));
        match self.registry.get(id, now_secs()) {
            Lookup::Found(record) if record.access.contains(who) => Ok(record),
            Lookup::Found(_) if bot => Err(Failure::unknown(langs)),
            Lookup::Found(record) => self.room_member(record, who, langs).await,
            Lookup::Expired(record) if bot && record.access.contains(who) => Err(Failure::new(
                FileFailure::FileExpired,
                l10n::text(langs, "files-share-expired", &[]),
            )),
            Lookup::Expired(_) | Lookup::Unknown => Err(Failure::unknown(langs)),
        }
    }

    async fn room_member(
        &self,
        record: FileRecord,
        who: &Accessor,
        langs: &Languages,
    ) -> Result<FileRecord, Failure> {
        if !record.rooms.is_empty()
            && !matches!(who, Accessor::Bot(_))
            && self.host.member_of_any_room(who, &record.rooms).await?
        {
            return Ok(record);
        }
        Err(Failure::new(
            FileFailure::NotShared,
            l10n::text(langs, "files-not-shared", &[]),
        ))
    }
}
