//! 各行为子模块共用：假时钟、临时库的现场、请求和计划夹具。

use super::*;

pub(super) const ALICE: &str = "@alice:one.example.test";
pub(super) const BOB: &str = "@bob:two.example.test";
pub(super) const CAROL: &str = "@carol:three.example.test";
pub(super) const PHONE: &str = "phone-a";
pub(super) const TABLET: &str = "tablet-b";

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(1_000_000) };
}

pub(super) fn clock() -> u64 {
    NOW.with(Cell::get)
}

pub(super) fn advance(ms: u64) {
    NOW.with(|now| now.set(now.get() + ms));
}

pub(super) fn fixture() -> (TempDir, Arc<Store>, SessionService) {
    NOW.with(|now| now.set(1_000_000));
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open(dir.path()).unwrap());
    let service = SessionService::with_clock(Arc::clone(&store), clock);
    (dir, store, service)
}

pub(super) fn item(id: &str) -> MediaItemRef {
    MediaItemRef {
        id: id.into(),
        kind: MediaKind::Audio,
        title: format!("曲目 {id}"),
        artist: None,
        album: None,
        artwork_url: None,
        duration_ms: Some(180_000),
        series: None,
        index: None,
        played: false,
        starred: false,
        source: None,
    }
}

pub(super) fn request(person: &str, device: &str, position_ms: u64) -> PlaybackRequest {
    PlaybackRequest {
        position_ms,
        audio: None,
        subtitle: None,
        item: item("track"),
        device: device.into(),
        person: person.into(),
        profile: DeviceProfile {
            direct_play: vec!["audio/flac".into()],
            max_bitrate: 1_000_000,
            hdr: false,
            container: vec!["flac".into()],
        },
    }
}

pub(super) fn track(index: u16, kind: TrackKind) -> MediaTrack {
    MediaTrack {
        index,
        language: "und".into(),
        label: None,
        kind,
        selected: index == 0,
    }
}

pub(super) fn plan() -> PlaybackPlan {
    PlaybackPlan {
        session: "provider-session".into(),
        stream: ProviderStream::Direct("https://provider.example.test/stream".into()),
        origin_stream: None,
        segments: vec![],
        audio: vec![track(0, TrackKind::Audio), track(1, TrackKind::Audio)],
        subtitles: vec![track(0, TrackKind::Subtitle), track(1, TrackKind::Subtitle)],
        seekable: true,
        duration_ms: 180_000,
        expires_at: 1_000_600_000,
    }
}

pub(super) fn play(
    service: &SessionService,
    person: &str,
    device: &str,
    position_ms: u64,
) -> (PlaybackSession, Option<PlaybackSessionIdAlias>) {
    service
        .start(&request(person, device, position_ms), plan())
        .unwrap()
}

pub(super) type PlaybackSessionIdAlias = wonton_protocol::media::PlaybackSessionId;

pub(super) fn stored(store: &Store, session: PlaybackSessionIdAlias) -> StoredSession {
    store.stored_session(session).unwrap()
}

pub(super) fn assert_illegal<T>(
    result: Result<T, SessionServiceError>,
    from: TaskStateAlias,
    to: TaskStateAlias,
) {
    match result {
        Err(SessionServiceError::Transition(IllegalTransition {
            from: got,
            to: reached,
        })) => assert_eq!((got, reached), (from, to)),
        Err(error) => panic!("应该是非法转移，拿到 {error}"),
        Ok(_) => panic!("应该报非法转移"),
    }
}

pub(super) type TaskStateAlias = wonton_protocol::media::TaskState;
