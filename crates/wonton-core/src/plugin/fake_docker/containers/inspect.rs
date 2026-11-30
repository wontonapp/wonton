//! 容器的 inspect、列表和 inspect 计数。

use axum::http::StatusCode;
use axum::response::Response;
use serde_json::{Value, json};

use super::super::networks::{endpoint_settings, published, running, state_name};
use super::super::{Resources, json_reply, labeled, query_param};

pub(super) fn count_inspect(docker: &mut Resources, name: &str) {
    *docker.inspect_count.entry(name.to_owned()).or_default() += 1;
}

pub(super) fn inspect_container(docker: &mut Resources, name: &str) -> Response {
    let healthy = json!({"Status": "running", "Running": true, "Health": {"Status": "healthy"}});
    let mut state = docker.states.get(name).cloned().unwrap_or(healthy);
    state
        .as_object_mut()
        .unwrap()
        .entry("StartedAt")
        .or_insert_with(|| json!("2026-01-01T00:00:00Z"));
    let created = docker.created.get(name).cloned().unwrap_or_default();
    let image = created["Image"].clone();
    // 创建请求里单独写了 `Config.Image` 时（`add_core_container`），inspect 的两处镜像就不一样。
    let config_image = created["Config"]["Image"]
        .as_str()
        .map(|_| created["Config"]["Image"].clone())
        .unwrap_or(image.clone());
    let networks: serde_json::Map<String, Value> = docker
        .endpoints
        .iter()
        .filter_map(|(network, endpoints)| {
            let mut settings = endpoint_settings(endpoints.get(name)?);
            if !running(&docker.states, name) {
                settings["IPAddress"] = json!("");
            }
            Some((network.clone(), settings))
        })
        .collect();
    json_reply(
        StatusCode::OK,
        json!({"Id": name, "Name": format!("/{name}"), "State": state, "Image": image, "RestartCount": 0,
               "Config": {"Image": config_image, "Labels": created["Labels"], "Env": created["Env"],
                          "User": created["User"], "Healthcheck": created["Healthcheck"]},
               "HostConfig": created["HostConfig"],
               "NetworkSettings": {"Networks": networks}}),
    )
}

pub(super) fn list_containers(docker: &Resources, query: &str) -> Response {
    let network = query_param(query, "filters")
        .and_then(|filters| serde_json::from_str::<Value>(&filters).ok())
        .and_then(|filters| filters["network"][0].as_str().map(str::to_owned));
    let on_network = |container: &str| match &network {
        Some(network) => docker
            .endpoints
            .get(network)
            .is_some_and(|endpoints| endpoints.contains_key(container)),
        None => true,
    };
    let list: Vec<Value> = labeled(&docker.containers, query)
        .filter(|(n, _)| on_network(n))
        .map(|(n, labels)| {
            json!({
                "Names": [format!("/{n}")],
                "Labels": labels,
                "State": state_name(&docker.states, n),
                "Ports": published(&docker.created, &docker.states, n),
            })
        })
        .collect();
    json_reply(StatusCode::OK, json!(list))
}
