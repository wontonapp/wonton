use serde_json::{Value, json};

use super::super::Bus;
use super::super::cards;

pub(super) fn list(bus: &Bus) -> Value {
    let plugins: Vec<Value> = bus
        .plugins
        .list()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "title": cards::text(&p.title),
                "version": p.version,
                "status": p.status,
                "url": p.url,
                "tools_error": bus.upstreams.tools_problem(&p.id),
            })
        })
        .collect();
    json!({ "plugins": plugins })
}
