//! 设备、成员和私有空间的检查（[`require_device`]），本次请求的 [`Caller`] 和审计，以及编号的解析。

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use iroh::EndpointId;
use wonton_protocol::{FILES_HEADER, FileFailure, FileId};

use super::super::api::languages;
use super::super::{Gateway, TunnelPeer};
use super::response::failure;
use crate::files::record::Accessor;
use crate::files::{Failure, FileEvent, Files, device_label};
use crate::l10n;
use crate::plugin::languages::Languages;

/// 通过了 [`require_device`] 的设备和文件服务。
#[derive(Clone)]
pub(super) struct Caller {
    pub(super) device: EndpointId,
    pub(super) files: Arc<Files>,
    pub(super) who: Accessor,
}

impl Caller {
    pub(super) fn audit(&self, event: &'static str, file: &str, outcome: &Result<(), Failure>) {
        self.files.audit(&FileEvent {
            event,
            device: device_label(&self.device),
            file,
            range: None,
            bots: None,
            outcome: outcome_of(outcome),
        });
    }
}

pub(super) fn outcome_of<T>(outcome: &Result<T, Failure>) -> &'static str {
    match outcome {
        Ok(_) => "ok",
        Err(failure) => failure.kind.as_str(),
    }
}

/// Every request checks the live device, membership and private-home permission.
pub(super) async fn require_device(
    State(gateway): State<Arc<Gateway>>,
    mut req: Request,
    next: Next,
) -> Response {
    let asked = req
        .headers()
        .get(FILES_HEADER)
        .is_some_and(|value| value.as_bytes() == b"1");
    let peer = req.extensions().get::<TunnelPeer>().copied();
    let device = peer
        .filter(|TunnelPeer(id)| gateway.tunnel.devices.contains(id))
        .map(|TunnelPeer(id)| id);
    let (true, Some(device)) = (asked, device) else {
        let langs = languages(req.headers());
        return failure(&Failure::new(
            FileFailure::Unauthenticated,
            l10n::text(
                &langs,
                "files-device-only",
                &[("header", FILES_HEADER.into())],
            ),
        ));
    };
    let Some(person) = gateway.device_person(peer) else {
        return failure(&Failure::new(
            FileFailure::FileUnknown,
            l10n::text(&languages(req.headers()), "files-not-found", &[]),
        ));
    };
    if !gateway.permissions(&person).private_bot {
        return failure(&Failure::new(
            FileFailure::NotShared,
            l10n::text(&languages(req.headers()), "files-not-shared", &[]),
        ));
    }
    let who = if person.is_owner() {
        Accessor::Owner
    } else {
        Accessor::User(person.username)
    };
    let Some(files) = gateway.files.clone() else {
        let langs = languages(req.headers());
        return failure(&Failure::new(
            FileFailure::ServiceUnavailable,
            l10n::text(&langs, "files-service-disabled", &[]),
        ));
    };
    req.extensions_mut().insert(Caller { device, files, who });
    next.run(req).await
}

/// 编号写得不对，和没有这个编号是一回事。
pub(super) fn parse_id(id: &str, langs: &Languages) -> Result<FileId, Failure> {
    id.parse().map_err(|_| {
        Failure::new(
            FileFailure::FileUnknown,
            l10n::text(langs, "files-not-found", &[]),
        )
    })
}
