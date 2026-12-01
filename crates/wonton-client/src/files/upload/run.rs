use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::FileFailure;

use super::create::create;
use super::deliver::deliver;
use super::offset::Offset;
use super::open::open;
use super::send::send;
use crate::files::FilesLink;
use crate::files::api::{Api, Problem};
use crate::files::store::{Job, Record};
use crate::l10n::{CATALOG, language};

pub(crate) async fn run(link: &Arc<FilesLink>, record: Record) -> Result<(), Problem> {
    let Job::Upload {
        source,
        mime_type,
        room,
        stamp,
        uploaded,
    } = record.job
    else {
        unreachable!("record job is not an upload");
    };
    let api = Api::connect(&link.home)?;
    let id = record.id;
    // 传完了只差发链接时，原文件可能已经删了，也不用再读。记下传完的不再问核心：放进 `transfers` 后 tus 可能不认这个编号了。
    let finished = match &record.file {
        Some(_) if uploaded => true,
        Some(file) => Offset::query(&api, file).await?.complete(),
        None => false,
    };
    let file = if finished {
        record.file.expect("finished upload has a file id")
    } else {
        let (source, now) = open(link, &source).await?;
        if stamp.is_some_and(|stamp| stamp != now) {
            return Err(Problem::Failed(
                FileFailure::LocalSourceUnavailable,
                l10n!(CATALOG, language(), "files-upload-source-changed"),
            ));
        }
        let file = match record.file {
            Some(file) => file,
            None => create(&api, &record.name, mime_type.as_deref(), now).await?,
        };
        // 编号先写盘再传字节：App 这时被杀，下次还能接着传，不用从头来。
        link.store.update(&id, |record| {
            record.file = Some(file.clone());
            record.total_bytes = Some(now.size);
            if let Job::Upload { stamp, .. } = &mut record.job {
                *stamp = Some(now);
            }
        });
        send(link, &api, &id, &file, source).await?;
        file
    };
    let updated = link.store.update(&id, |record| {
        if let Job::Upload { uploaded, .. } = &mut record.job {
            *uploaded = true;
        }
    });
    if let Some(total) = updated.and_then(|record| record.total_bytes) {
        link.store.progress(&id, total);
    }
    if let Some(room) = room {
        deliver(link, &api, &file, &room).await?;
    }
    Ok(())
}
