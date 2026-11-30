use wonton_protocol::FileFailure;

use super::super::record::{Accessor, Origin};
use super::super::test_support::Fixture;
use super::super::{BotRef, Failure};
use crate::plugin::PluginId;
use crate::plugin::manager::now_secs;

pub(super) fn hermes() -> BotRef {
    BotRef {
        name: "hermes".into(),
        plugin: PluginId::parse("app.files").unwrap(),
    }
}

pub(crate) fn kind<T: std::fmt::Debug>(result: Result<T, Failure>) -> FileFailure {
    result.unwrap_err().kind
}

pub(crate) fn plugin_record(f: &Fixture, name: &str) -> super::record::FileRecord {
    record_of(f, "app.immich", "immich://a", name)
}

pub(crate) fn record_of(
    f: &Fixture,
    plugin: &str,
    uri: &str,
    name: &str,
) -> super::record::FileRecord {
    let plugin = PluginId::parse(plugin).unwrap();
    f.host
        .services
        .lock()
        .unwrap()
        .insert(plugin.to_string(), Default::default());
    let origin = Origin::Plugin {
        plugin,
        uri: uri.into(),
        internal_url: None,
    };
    let id = f.save(name, origin, [Accessor::Owner].into());
    let super::record::Lookup::Found(record) = f.files.registry.get(&id, now_secs()) else {
        panic!("刚存的记录");
    };
    record
}
