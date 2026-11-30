//! HTTP 上的写法：错误类别和状态码、错误体、请求头、文件信息，以及核心更新时多出来取值的容忍。

use super::*;

/// 契约：和 ADR-0020 的“错误”一节一一对应。类别写在 HTTP 响应、响应头和工具错误里，改了两边就对不上。
#[test]
fn failure_kinds_and_http_statuses_are_stable() {
    let table = [
        (FileFailure::Unauthenticated, "unauthenticated", Some(401)),
        (FileFailure::NotShared, "not_shared", Some(403)),
        (
            FileFailure::PermissionDenied,
            "permission_denied",
            Some(403),
        ),
        (FileFailure::FileUnknown, "file_unknown", Some(404)),
        (FileFailure::FileExpired, "file_expired", None),
        (FileFailure::FileGone, "file_gone", Some(410)),
        (FileFailure::FileChanged, "file_changed", Some(409)),
        (FileFailure::NotViewable, "not_viewable", Some(404)),
        (FileFailure::InvalidInput, "invalid_input", Some(400)),
        (FileFailure::StorageFull, "storage_full", Some(507)),
        (
            FileFailure::PluginUnavailable,
            "plugin_unavailable",
            Some(503),
        ),
        (FileFailure::UpstreamError, "upstream_error", Some(502)),
        (
            FileFailure::ResourceTooLarge,
            "resource_too_large",
            Some(502),
        ),
        (
            FileFailure::ServiceUnavailable,
            "service_unavailable",
            Some(503),
        ),
        (FileFailure::Internal, "internal", Some(500)),
        (
            FileFailure::TransportUnavailable,
            "transport_unavailable",
            None,
        ),
        (FileFailure::Protocol, "protocol", None),
        (FileFailure::UnsupportedFormat, "unsupported_format", None),
        (
            FileFailure::LocalSourceUnavailable,
            "local_source_unavailable",
            None,
        ),
        (
            FileFailure::LocalPermissionDenied,
            "local_permission_denied",
            None,
        ),
        (FileFailure::LocalStorageFull, "local_storage_full", None),
        (FileFailure::LocalIo, "local_io", None),
    ];
    for (failure, kind, status) in table {
        assert_eq!(failure.as_str(), kind);
        assert_eq!(serde_json::to_value(failure).unwrap(), json!(kind));
        assert_eq!(
            serde_json::from_value::<FileFailure>(json!(kind)).unwrap(),
            failure
        );
        assert_eq!(failure.http_status(), status, "{kind}");
    }
}

/// 契约：HTTP 错误体和请求头的写法。
#[test]
fn http_wire_format_is_stable() {
    let body = FileErrorBody {
        error: FileError {
            kind: FileFailure::FileGone,
            message: "文件已被移动或删除".into(),
        },
    };
    assert_eq!(
        serde_json::to_value(&body).unwrap(),
        json!({"error": {"kind": "file_gone", "message": "文件已被移动或删除"}})
    );
    assert_eq!(round_trip(&body), body);
    assert_eq!(FILES_HEADER, "X-Wonton-Files");
    assert_eq!(FILE_ERROR_HEADER, "X-Wonton-Error");
    assert_eq!(
        serde_json::to_value(FileGrantRequest {
            room: "!room:home.example".into(),
        })
        .unwrap(),
        json!({"room": "!room:home.example"})
    );
}

/// 契约：`GET /_wonton/files/{id}` 的写法。
#[test]
fn file_info_wire_format_is_stable() {
    let info = FileInfo {
        id: id(),
        name: "IMG_1234.jpg".into(),
        mime_type: Some("image/jpeg".into()),
        size: Some(4_404_019),
        source: FileSource::Bot {
            name: "hermes".into(),
            plugin: "app.immich".into(),
        },
        has_thumbnail: true,
    };
    assert_eq!(
        serde_json::to_value(&info).unwrap(),
        json!({
            "id": ID,
            "name": "IMG_1234.jpg",
            "mime_type": "image/jpeg",
            "size": 4_404_019,
            "source": {"type": "bot", "name": "hermes", "plugin": "app.immich"},
            "has_thumbnail": true,
        })
    );
    assert_eq!(round_trip(&info), info);
}

/// 核心可能比 App 新：不认识的取值落到兜底的变体，多出来的字段被忽略。
#[test]
fn values_from_a_newer_core_still_parse() {
    let info: FileInfo = serde_json::from_value(json!({
        "id": ID,
        "name": "a",
        "mime_type": null,
        "size": null,
        "source": {"type": "family", "member": "妈妈"},
        "has_thumbnail": false,
        "added_in_a_later_version": true,
    }))
    .unwrap();
    assert_eq!(info.source, FileSource::Unknown);
    let body: FileErrorBody = serde_json::from_value(json!({
        "error": {"kind": "quota_exceeded", "message": "x"},
    }))
    .unwrap();
    assert_eq!(body.error.kind, FileFailure::Other);
}
