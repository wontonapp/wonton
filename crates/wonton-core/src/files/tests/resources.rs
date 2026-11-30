use wonton_protocol::FileFailure;

use super::super::record::{Accessor, Lookup, Origin};
use super::super::resource::RemoteRequest;
use super::super::test_support::Fixture;
use super::common::{hermes, kind, plugin_record};
use crate::files::test_support::any_langs;
use crate::plugin::PluginId;
use crate::plugin::manager::now_secs;

#[tokio::test]
async fn plugin_resources_depend_on_their_plugin() {
    let f = Fixture::new();
    let plugin = PluginId::parse("app.immich").unwrap();
    let id = f.save(
        "a.heic",
        Origin::Plugin {
            plugin: plugin.clone(),
            uri: "immich://a".into(),
            internal_url: None,
        },
        [Accessor::Owner].into(),
    );
    assert_eq!(
        kind(f.files.info(&id, &Accessor::Owner, &any_langs()).await),
        FileFailure::PluginUnavailable
    );
    f.host
        .services
        .lock()
        .unwrap()
        .insert(plugin.to_string(), Default::default());
    let info = f
        .files
        .info(&id, &Accessor::Owner, &any_langs())
        .await
        .unwrap();
    assert_eq!(info.size, None);
    assert_eq!(info.mime_type.as_deref(), Some("image/heic"));
    assert!(!info.has_thumbnail, "解不了 HEIC");
}

#[tokio::test]
async fn internal_urls_must_point_at_the_plugins_own_service() {
    let f = Fixture::new();
    let plugin = PluginId::parse("app.immich").unwrap();
    f.host.services.lock().unwrap().insert(
        plugin.to_string(),
        [("server".to_owned(), "127.0.0.1:1".to_owned())].into(),
    );
    let register = |url: &'static str| {
        let plugin = plugin.clone();
        let files = f.files.clone();
        async move {
            files
                .register_resource(
                    &hermes(),
                    &plugin,
                    "immich://a",
                    Some(url),
                    "a.jpg",
                    None,
                    None,
                    &any_langs(),
                )
                .await
        }
    };
    assert!(register("http://server:2283/a").await.is_ok());
    for url in [
        "http://hydra:4445/admin",
        "http://tuwunel:8008/_synapse/admin",
        "http://127.0.0.1:4445/",
        "https://server/a",
    ] {
        assert_eq!(
            kind(register(url).await),
            FileFailure::PermissionDenied,
            "{url}"
        );
    }
}

#[tokio::test]
async fn head_fails_like_get_for_a_resource_that_cannot_be_read() {
    let f = Fixture::new();
    let head = || RemoteRequest {
        method: hyper::Method::HEAD,
        ..RemoteRequest::whole()
    };
    let record = plugin_record(&f, "a.bin");
    f.declare_size(&record.id, super::MAX_RESOURCE_BYTES as u64 + 1);
    let Lookup::Found(record) = f.files.registry.get(&record.id, now_secs()) else {
        panic!("刚存的记录");
    };
    for request in [head(), RemoteRequest::whole()] {
        let failed = f
            .files
            .content(&record, request, &any_langs())
            .await
            .err()
            .unwrap();
        assert_eq!(failed.kind, FileFailure::ResourceTooLarge);
    }

    f.declare_size(&record.id, 8);
    let Lookup::Found(record) = f.files.registry.get(&record.id, now_secs()) else {
        panic!("刚存的记录");
    };
    assert!(f.files.content(&record, head(), &any_langs()).await.is_ok());
    let plugin = PluginId::parse("app.immich").unwrap();
    f.host.without_mcp.lock().unwrap().push(plugin.to_string());
    for request in [head(), RemoteRequest::whole()] {
        let failed = f
            .files
            .content(&record, request, &any_langs())
            .await
            .err()
            .unwrap();
        assert_eq!(failed.kind, FileFailure::PluginUnavailable);
    }
}
