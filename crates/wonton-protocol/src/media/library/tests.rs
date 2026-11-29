use serde::Serialize;

use super::super::{MediaFailure, MediaFailureCode, MediaKind};
use super::*;

fn asset() -> PhotoAsset {
    PhotoAsset {
        id: "a1".into(),
        kind: MediaKind::Photo,
        taken_at: 1_700_000_000_000,
        aspect: Some(4.0 / 3.0),
        duration_ms: None,
        live: true,
        favorite: false,
        owner: Some("mom".into()),
        thumbhash: Some("1QcSHQRnh493V4dIh4eXh1h4kJUI".into()),
    }
}

fn album() -> Album {
    Album {
        id: "al1".into(),
        title: "海边".into(),
        count: 14,
        owner: AlbumOwner::Household,
        shared: true,
        cover: Some("a1".into()),
        members: vec!["mom".into(), "dad".into()],
        updated_at: Some(1_700_000_000_000),
    }
}

fn roundtrip<T>(value: &T) -> T
where
    T: Serialize + serde::de::DeserializeOwned,
{
    serde_json::from_value(serde_json::to_value(value).unwrap()).unwrap()
}

#[test]
fn paths_join_expected() {
    assert_eq!(timeline_bucket_path("2026-11"), "/library/timeline/2026-11");
    assert_eq!(album_path("al1"), "/library/albums/al1");
    assert_eq!(library_item_path("a1"), "/library/items/a1");
    assert_eq!(person_thumbnail_path("p1"), "/library/people/p1/thumbnail");
    assert_eq!(
        library_content_path("a1", &Rendition::Live),
        "/library/items/a1/content?rendition=live"
    );
    assert_eq!(album_path("a/b c"), "/library/albums/a%2Fb%20c");
    assert_eq!(album_path(".."), "/library/albums/%2E%2E");
    assert_eq!(
        library_content_path("../x", &Rendition::Other("h dr?".into())),
        "/library/items/..%2Fx/content?rendition=h%20dr%3F"
    );
    for path in [
        PATH_LIBRARY_TIMELINE,
        PATH_LIBRARY_ALBUMS,
        PATH_LIBRARY_SEARCH,
        PATH_LIBRARY_PEOPLE,
        PATH_LIBRARY_ACTIONS,
    ] {
        assert!(path.starts_with(PATH_LIBRARY));
    }
}

#[test]
fn asset_pages_roundtrip_and_omit_empty_fields() {
    let page = AssetPage {
        assets: vec![asset()],
        cursor: Some("next".into()),
    };
    assert_eq!(roundtrip(&page), page);

    let bare: PhotoAsset = serde_json::from_value(serde_json::json!({
        "id": "a2", "kind": "video", "taken_at": 1
    }))
    .unwrap();
    assert!(!bare.live && !bare.favorite && bare.owner.is_none());
    let json = serde_json::to_value(&bare).unwrap();
    assert!(json.get("aspect").is_none() && json.get("thumbhash").is_none());
}

#[test]
fn album_page_flattens_assets_next_to_album() {
    let page = AlbumPage {
        album: album(),
        page: AssetPage {
            assets: vec![asset()],
            cursor: None,
        },
    };
    let json = serde_json::to_value(&page).unwrap();
    assert_eq!(json["assets"][0]["id"], "a1");
    assert_eq!(json["album"]["owner"], "household");
    assert_eq!(roundtrip(&page), page);
}

#[test]
fn album_owner_reads_people_and_falls_to_other() {
    let owner: AlbumOwner = serde_json::from_str("\"person:mom\"").unwrap();
    assert_eq!(owner, AlbumOwner::Person("mom".into()));
    assert_eq!(serde_json::to_value(&owner).unwrap(), "person:mom");
    for raw in ["\"guest\"", "\"person:\""] {
        let owner: AlbumOwner = serde_json::from_str(raw).unwrap();
        assert!(matches!(owner, AlbumOwner::Other(_)));
        assert_eq!(serde_json::to_string(&owner).unwrap(), raw);
    }
}

#[test]
fn unknown_rendition_falls_to_other_and_roundtrips() {
    let rendition: Rendition = serde_json::from_str("\"hdr\"").unwrap();
    assert_eq!(rendition, Rendition::Other("hdr".into()));
    assert_eq!(rendition.as_str(), "hdr");
    assert_eq!(serde_json::to_value(&rendition).unwrap(), "hdr");
    assert_eq!(
        serde_json::to_value(Rendition::Playback).unwrap(),
        "playback"
    );
}

#[test]
fn actions_are_tagged_and_unknown_ones_are_rejected() {
    let action = LibraryAction::CreateAlbum {
        title: "家庭群本周".into(),
        ids: vec!["a1".into()],
        share_with: vec!["mom".into()],
    };
    let json = serde_json::to_value(&action).unwrap();
    assert_eq!(json["kind"], "create_album");
    assert_eq!(roundtrip(&action), action);

    let bare: LibraryAction =
        serde_json::from_value(serde_json::json!({"kind": "create_album", "title": "空"})).unwrap();
    assert!(matches!(bare, LibraryAction::CreateAlbum { ids, .. } if ids.is_empty()));

    let unknown = serde_json::from_value::<LibraryAction>(
        serde_json::json!({"kind": "rotate", "ids": ["a1"]}),
    );
    assert!(unknown.is_err());
}

#[test]
fn each_action_names_the_kind_it_is_sent_as() {
    let ids = || vec!["a1".to_owned()];
    let album = || "al1".to_owned();
    let actions = [
        LibraryAction::Favorite {
            ids: ids(),
            favorite: true,
        },
        LibraryAction::CreateAlbum {
            title: "t".into(),
            ids: ids(),
            share_with: Vec::new(),
        },
        LibraryAction::AddToAlbum {
            album: album(),
            ids: ids(),
        },
        LibraryAction::RemoveFromAlbum {
            album: album(),
            ids: ids(),
        },
        LibraryAction::ShareAlbum {
            album: album(),
            people: vec!["mom".into()],
        },
        LibraryAction::Trash { ids: ids() },
        LibraryAction::Restore { ids: ids() },
    ];
    for action in actions {
        let tag = serde_json::to_value(&action).unwrap()["kind"].clone();
        assert_eq!(serde_json::to_value(action.kind()).unwrap(), tag);
    }
}

#[test]
fn features_keep_unknown_actions_and_default_to_read_only() {
    let features: LibraryFeatures = serde_json::from_value(serde_json::json!({
        "actions": ["favorite", "rotate"],
    }))
    .unwrap();
    assert_eq!(
        features.actions,
        vec![
            LibraryActionKind::Favorite,
            LibraryActionKind::Other("rotate".into())
        ]
    );
    assert_eq!(roundtrip(&features), features);
    let read_only: LibraryFeatures = serde_json::from_value(serde_json::json!({})).unwrap();
    assert!(read_only.actions.is_empty());
}

#[test]
fn action_results_carry_failures_by_item() {
    let result = LibraryActionResult {
        changed: 2,
        album: Some(album()),
        failed: vec![ActionFailure {
            id: "a9".into(),
            failure: MediaFailure {
                code: MediaFailureCode::PermissionDenied,
                message: "not the owner".into(),
                retry_after_secs: None,
            },
        }],
    };
    assert_eq!(roundtrip(&result), result);
    let empty: LibraryActionResult =
        serde_json::from_value(serde_json::json!({"changed": 0})).unwrap();
    assert!(empty.failed.is_empty() && empty.album.is_none());
}

#[test]
fn search_query_omits_unset_fields() {
    let query = SearchQuery {
        q: Some("海边日落".into()),
        kind: Some(MediaKind::Photo),
        ..SearchQuery::default()
    };
    let json = serde_json::to_value(&query).unwrap();
    assert_eq!(json, serde_json::json!({"q": "海边日落", "kind": "photo"}));
    assert_eq!(roundtrip(&query), query);
    assert_eq!(
        query.path(),
        "/library/search?q=%E6%B5%B7%E8%BE%B9%E6%97%A5%E8%90%BD&kind=photo"
    );
    assert_eq!(SearchQuery::default().path(), PATH_LIBRARY_SEARCH);
}

#[test]
fn detail_and_people_roundtrip() {
    let detail = PhotoDetail {
        asset: asset(),
        width: Some(4032),
        height: Some(3024),
        file_name: Some("IMG_0001.HEIC".into()),
        size: Some(2_400_000),
        description: None,
        camera: Some("iPhone 15".into()),
        lens: None,
        place: vec!["青岛".into(), "山东".into(), "中国".into()],
        location: Some(GeoPoint {
            lat: 36.06,
            lon: 120.38,
        }),
        people: vec![PersonRef {
            id: "p1".into(),
            name: "奶奶".into(),
        }],
    };
    assert_eq!(roundtrip(&detail), detail);
    let people = People {
        people: vec![PersonEntry {
            id: "p1".into(),
            name: "奶奶".into(),
        }],
    };
    assert_eq!(roundtrip(&people), people);
    let timeline = Timeline {
        buckets: vec![TimelineBucket {
            month: "2026-11".into(),
            count: 120,
        }],
    };
    assert_eq!(roundtrip(&timeline), timeline);
}
