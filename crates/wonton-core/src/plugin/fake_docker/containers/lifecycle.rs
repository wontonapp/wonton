//! 容器的创建、启动、删除，以及随之从端点、状态里没掉。

use axum::http::StatusCode;
use axum::response::Response;
use serde_json::{Value, json};

use super::super::networks::{record_endpoint, running};
use super::super::{Resources, gone, json_reply, labels_of};

/// Docker 在 start 时才分配地址：同网络里别的运行中容器已经占着同一个固定 IP，start 报这句
/// （真 Docker 29.7.2 原话，复审 451 实测）。返回撞上的容器名。
pub(super) fn address_conflict(docker: &Resources, name: &str) -> Option<String> {
    for (network, endpoints) in &docker.endpoints {
        let Some(mine) = endpoints.get(name) else {
            continue;
        };
        let Some(wanted) = mine["IPAMConfig"]["IPv4Address"].as_str() else {
            continue;
        };
        for (other, endpoint) in endpoints {
            if other == name || endpoint["IPAMConfig"]["IPv4Address"].as_str() != Some(wanted) {
                continue;
            }
            if running(&docker.states, other) {
                return Some(other.clone());
            }
        }
        let _ = network;
    }
    None
}

/// 创建容器。镜像记录被清掉时 Docker 对创建回 404（#666），容器不会留下来。
pub(super) fn create(docker: &mut Resources, name: &str, body: Value) -> Response {
    if docker
        .create_error
        .as_ref()
        .is_some_and(|(target, _)| target == name)
        && let Some((_, message)) = docker.create_error.take()
    {
        return json_reply(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"message": message}),
        );
    }
    if let Some(image) = body["Image"].as_str()
        && docker.missing_images.contains(image)
    {
        return json_reply(
            StatusCode::NOT_FOUND,
            json!({"message": format!("No such image: {image}")}),
        );
    }
    docker.archives.remove(name);
    docker.containers.insert(name.to_owned(), labels_of(&body));
    let networks = body["NetworkingConfig"]["EndpointsConfig"].as_object();
    for (network, endpoint) in networks.into_iter().flatten() {
        docker
            .endpoints
            .entry(network.clone())
            .or_default()
            .insert(name.to_owned(), endpoint.clone());
        // 创建时带的端点也是这个网络最近一次的接入（GatewayPriority 之类的断言看它）；和已有的合并。
        record_endpoint(docker, network, endpoint);
    }
    // 和 Docker 一样：`NetworkMode` 写网络名时，容器接在这个网络上。
    if let Some(mode) = body["HostConfig"]["NetworkMode"].as_str()
        && docker.networks.contains_key(mode)
        && !docker
            .endpoints
            .get(mode)
            .is_some_and(|e| e.contains_key(name))
    {
        docker
            .endpoints
            .entry(mode.to_owned())
            .or_default()
            .insert(name.to_owned(), json!({}));
    }
    docker.created.insert(name.to_owned(), body);
    *docker.creation_count.entry(name.to_owned()).or_default() += 1;
    json_reply(StatusCode::CREATED, json!({"Id": name, "Warnings": []}))
}

pub(super) fn start_container(docker: &mut Resources, name: &str) -> Response {
    if let Some(message) = &docker.start_error {
        return json_reply(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"message": message}),
        );
    }
    if let Some(other) = address_conflict(docker, name) {
        // start 失败的容器停在 created 态：不运行、不占地址。
        docker.states.insert(
            name.to_string(),
            json!({"Status": "created", "Running": false}),
        );
        return json_reply(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"message": format!("failed to set up container networking: Address already in use: {other} holds the fixed address")}),
        );
    }
    if let Some(state) = docker.start_states.get(name).cloned() {
        docker.states.insert(name.to_owned(), state);
    } else if let Some(previous) = docker.restartable.remove(name) {
        if let Some(state) = previous {
            docker.states.insert(name.to_owned(), state);
        } else {
            docker.states.remove(name);
        }
    } else if docker
        .states
        .get(name)
        .is_some_and(|s| s["Status"] == "created")
    {
        // 只有"建了没起起来"的标记要清掉；测试预置的状态（退出、不健康）照旧保留——真 Docker 里
        // start 后立刻退出或起不健康是常有的事，安装的健康门禁靠它模拟。
        docker.states.remove(name);
    }
    gone(true)
}

/// 容器连同端点、状态一起从假 Docker 里没掉，记下当时的写操作条数。`created` / `archives` 是历史记录
/// （最近一次创建请求、一次性容器写下的东西），容器没了也留着，测试靠它们看它怎么被建的。
pub(super) fn drop_container(docker: &mut Resources, name: &str) {
    docker.removing.remove(name);
    docker.containers.remove(name);
    docker.states.remove(name);
    docker.restartable.remove(name);
    for endpoints in docker.endpoints.values_mut() {
        endpoints.remove(name);
    }
    docker
        .removed_at
        .insert(name.to_owned(), docker.writes.len());
}
