//! 附件区里的照片和文件：放进附件区、本机存下的字节、上传进度和失败重试。

use std::collections::HashSet;
use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::{
    AttachmentFailure, AttachmentState, CoreError, ImageUpload, RoomTransfers, UploadSource,
};

use super::link::Inner;
use super::state::{Body, Item, MAX_ATTACHMENTS, Thumbnail};
use super::validate::{
    attachment_not_found, check_file_name, check_image_type, invalid, random_hex,
};
use super::{ComposerLink, worker};
use crate::l10n::{CATALOG, language};

pub(super) fn file_item(source: UploadSource, name: String, mime_type: Option<String>) -> Item {
    Item {
        id: random_hex(),
        name,
        mime_type,
        size: None,
        body: Body::File {
            source,
            transfer: None,
            file: None,
            granted: false,
        },
        state: AttachmentState::Uploading { progress: None },
    }
}

impl ComposerLink {
    /// 从房间的传输条里拿掉附件区自己的上传：它们画在附件区和待发消息里，传输条再列一遍就重了；又因为不带房间，
    /// 不拿掉的话每个房间都会列。
    pub(crate) fn hide_own_uploads(&self, mut listed: RoomTransfers) -> RoomTransfers {
        let own: HashSet<String> = {
            let inner = self.lock();
            inner
                .state
                .rooms
                .values()
                .flat_map(|room| {
                    room.tray
                        .iter()
                        .chain(room.outgoing.iter().flat_map(|outgoing| &outgoing.items))
                })
                .filter_map(|item| match &item.body {
                    Body::File {
                        transfer: Some(transfer),
                        ..
                    } => Some(transfer.clone()),
                    _ => None,
                })
                .collect()
        };
        listed.here.retain(|transfer| !own.contains(&transfer.id));
        listed
    }

    fn check_room_has_space(&self, room: &str) -> Result<(), CoreError> {
        let inner = self.lock();
        let used = inner
            .state
            .rooms
            .get(room)
            .map_or(0, |room| room.tray.len());
        if used >= MAX_ATTACHMENTS {
            return Err(invalid(l10n!(
                CATALOG,
                language(),
                "composer-tray-full",
                max = MAX_ATTACHMENTS
            )));
        }
        Ok(())
    }

    fn add(self: &Arc<Self>, room: &str, item: Item) -> Result<String, CoreError> {
        let id = item.id.clone();
        let ((), saved) = self.change(room, |state| {
            state
                .rooms
                .entry(room.to_owned())
                .or_default()
                .tray
                .push(item);
        });
        if let Err(error) = saved {
            // 存不上就不放进附件区：主人看到错误，附件区里也没有它。撤回的这次存盘多半也存不上，不再报。
            let _ = self.change(room, |state| {
                if let Some(room) = state.rooms.get_mut(room) {
                    room.tray.retain(|item| item.id != id);
                }
            });
            self.disk.forget(&id);
            return Err(error);
        }
        if self.lock().fail_next.remove(room) {
            self.show(
                room,
                &id,
                AttachmentState::Failed {
                    reason: AttachmentFailure::Upstream,
                    message: "ui-fake: upload failed on purpose".into(),
                },
            );
        } else {
            self.start_worker(room, &id);
        }
        Ok(id)
    }

    pub(crate) fn add_image(
        self: &Arc<Self>,
        room: &str,
        image: ImageUpload,
    ) -> Result<String, CoreError> {
        check_image_type(&image)?;
        self.uplink.check_send(room, None)?;
        self.check_room_has_space(room)?;
        let item = self.image_item(image)?;
        self.add(room, item)
    }

    /// 假数据入口（`ui-fake`）没有登录，照样放进附件区：只跳过「房间能发」的检查，上传由 worker 照常等联网。
    #[cfg(feature = "ui-fake")]
    pub(crate) fn add_image_offline(
        self: &Arc<Self>,
        room: &str,
        image: ImageUpload,
    ) -> Result<String, CoreError> {
        check_image_type(&image)?;
        self.check_room_has_space(room)?;
        let item = self.image_item(image)?;
        let id = self.add(room, item)?;
        // 界面测试叫停时停在照片已经进附件区、还没发这一步；先放开锁，放行的调用还要进来。
        let wait = self.lock().holds.remove(room);
        if let Some(wait) = wait {
            let _ = wait.recv();
        }
        Ok(id)
    }

    /// 同 [`add_image_offline`](Self::add_image_offline)，文件那侧。
    #[cfg(feature = "ui-fake")]
    pub(crate) fn add_file_offline(
        self: &Arc<Self>,
        room: &str,
        source: UploadSource,
        name: String,
        mime_type: Option<String>,
    ) -> Result<String, CoreError> {
        check_file_name(&name)?;
        self.check_room_has_space(room)?;
        let item = file_item(source, name, mime_type);
        self.add(room, item)
    }

    pub(crate) fn add_file(
        self: &Arc<Self>,
        room: &str,
        source: UploadSource,
        name: String,
        mime_type: Option<String>,
    ) -> Result<String, CoreError> {
        check_file_name(&name)?;
        self.uplink.check_send(room, None)?;
        self.check_room_has_space(room)?;
        self.add(room, file_item(source, name, mime_type))
    }

    /// 照片的字节存进附件区目录，返回还没放进任何地方的一项。
    pub(super) fn image_item(&self, image: ImageUpload) -> Result<Item, CoreError> {
        let id = random_hex();
        self.disk.save_image(
            &id,
            &image.data,
            image
                .thumbnail
                .as_ref()
                .map(|thumbnail| thumbnail.data.as_slice()),
        )?;
        Ok(Item {
            id,
            name: image.filename,
            mime_type: Some(image.mime_type),
            size: Some(u64::try_from(image.data.len()).unwrap_or(u64::MAX)),
            body: Body::Image {
                width: image.width,
                height: image.height,
                thumbnail: image.thumbnail.map(|thumbnail| Thumbnail {
                    mime_type: thumbnail.mime_type,
                    width: thumbnail.width,
                    height: thumbnail.height,
                }),
                uploaded: None,
            },
            state: AttachmentState::Uploading { progress: None },
        })
    }

    /// 停下附件的上传、删掉本机存的字节。
    pub(super) fn discard(&self, inner: &mut Inner, item: &Item) {
        if let Some(worker) = inner.workers.remove(&item.id) {
            worker.abort();
        }
        if let Body::File {
            transfer: Some(transfer),
            ..
        } = &item.body
        {
            self.uplink.drop_file(transfer);
        }
        self.disk.forget(&item.id);
    }

    pub(crate) fn remove(&self, room: &str, id: &str) -> Result<(), CoreError> {
        let mut inner = self.lock();
        let tray = inner
            .state
            .rooms
            .get_mut(room)
            .map(|room| &mut room.tray)
            .ok_or_else(attachment_not_found)?;
        let position = tray
            .iter()
            .position(|item| item.id == id)
            .ok_or_else(attachment_not_found)?;
        let item = tray.remove(position);
        self.discard(&mut inner, &item);
        inner.state.prune(room);
        let saved = self.disk.save(&inner.state);
        Self::publish(&inner, room);
        saved
    }

    /// 失败的附件从头再传；重置附件和所属待发消息必须一起完成，发送任务不能再看到旧的失败。
    pub(super) fn restart(self: &Arc<Self>, room: &str, id: &str) {
        let mut dropped = None;
        let mut restarted = false;
        self.record(room, |state| {
            let Some(item) = state.item_mut(room, id) else {
                return;
            };
            if !matches!(item.state, AttachmentState::Failed { .. }) {
                return;
            }
            if let Body::File { transfer, .. } = &mut item.body {
                dropped = transfer.take();
            }
            item.state = AttachmentState::Uploading { progress: None };
            restarted = true;
            if let Some(outgoing) = state.rooms.get_mut(room).and_then(|room| {
                room.outgoing
                    .iter_mut()
                    .find(|outgoing| outgoing.items.iter().any(|item| item.id == id))
            }) {
                outgoing.failure = None;
            }
        });
        if !restarted {
            return;
        }
        if let Some(transfer) = dropped {
            self.uplink.drop_file(&transfer);
        }
        self.start_worker(room, id);
    }

    pub(crate) fn retry(self: &Arc<Self>, room: &str, id: &str) -> Result<(), CoreError> {
        let failed = {
            let inner = self.lock();
            let item = inner
                .state
                .item(room, id)
                .ok_or_else(attachment_not_found)?;
            matches!(item.state, AttachmentState::Failed { .. })
        };
        if failed {
            self.restart(room, id);
        }
        Ok(())
    }

    pub(crate) fn thumbnail(&self, room: &str, id: &str) -> Result<Vec<u8>, CoreError> {
        let is_image = self.lock().state.item(room, id).is_some_and(Item::is_image);
        if !is_image {
            return Err(attachment_not_found());
        }
        match self.disk.thumbnail(id)? {
            Some(thumbnail) => Ok(thumbnail),
            None => self.disk.image(id),
        }
    }

    /// 附件区里有一张没传上去的照片或文件时，点发送会被拒：重试和删都在附件区里，这里只给原因。
    pub(crate) fn reject_if_failed(&self, room: &str) -> Result<(), CoreError> {
        if self.has_failed(room) {
            return Err(invalid(l10n!(CATALOG, language(), "composer-has-failed")));
        }
        Ok(())
    }

    fn has_failed(&self, room: &str) -> bool {
        let inner = self.lock();
        inner.state.rooms.get(room).is_some_and(|room| {
            room.tray
                .iter()
                .any(|item| matches!(item.state, AttachmentState::Failed { .. }))
        })
    }

    /// 假数据入口（`ui-fake`）：下一条放进附件区的东西直接标成上传失败。
    /// 相册面板选完就发，没有机会在中间把它标红。
    pub(crate) fn fail_next_for_test(&self, room: &str) {
        self.lock().fail_next.insert(room.to_owned());
    }

    /// 假数据入口（`ui-fake`）：下一张放进附件区的照片在进附件区以后停住，直到 [`Self::release_held_for_test`]。
    /// 转码和发送之间只有很短一段，界面测试靠它停在那里看点两下、等的时候又打字的样子。
    pub(crate) fn hold_next_for_test(&self, room: &str) {
        let (release, wait) = std::sync::mpsc::channel();
        let mut inner = self.lock();
        inner.holds.insert(room.to_owned(), wait);
        inner.hold_releases.insert(room.to_owned(), release);
    }

    /// 放走 [`Self::hold_next_for_test`] 停住的那张照片。
    pub(crate) fn release_held_for_test(&self, room: &str) {
        if let Some(release) = self.lock().hold_releases.remove(room) {
            let _ = release.send(());
        }
    }

    /// 假数据入口（`ui-fake`）没有真上传，界面测试靠它把附件标成上传失败，走到被拒的分支。
    pub(crate) fn fail_for_test(&self, room: &str, id: &str) -> Result<(), CoreError> {
        let found = {
            let inner = self.lock();
            inner.state.item(room, id).is_some()
        };
        if !found {
            return Err(attachment_not_found());
        }
        self.record(room, |state| {
            if let Some(item) = state.item_mut(room, id) {
                item.state = AttachmentState::Failed {
                    reason: AttachmentFailure::Upstream,
                    message: "ui-fake: upload failed on purpose".into(),
                };
            }
        });
        Ok(())
    }

    /// 假数据入口（`ui-fake`）没有真发送：发出去以后把附件区清掉，和真发送一样；存不上只记日志。
    pub(crate) fn clear_for_test(&self, room: &str) {
        self.record(room, |state| {
            if let Some(room) = state.rooms.get_mut(room) {
                room.tray.clear();
            }
        });
    }

    pub(super) fn start_worker(self: &Arc<Self>, room: &str, id: &str) {
        let task = self.runtime.spawn(worker::upload(
            Arc::downgrade(self),
            room.to_owned(),
            id.to_owned(),
        ));
        if let Some(previous) = self.lock().workers.insert(id.to_owned(), task) {
            previous.abort();
        }
    }
}
