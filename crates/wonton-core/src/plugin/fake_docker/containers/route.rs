//! 按方法与路径分发 `/containers...` 请求：日志、exec、归档、删除和查询。

use axum::body::Bytes;
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use super::super::files::archive_of;
use super::super::update::update_container;
use super::super::{FakeExec, Resources, gone, json_reply, query_param};
use super::inspect::{count_inspect, inspect_container, list_containers};
use super::lifecycle::{create, drop_container, start_container};

#[allow(clippy::too_many_lines)] // 假路由按动词和路径穷举，拆开只会把共用的预检和变量搬来搬去。
pub(crate) fn containers(
    docker: &mut Resources,
    method: &Method,
    parts: &[&str],
    query: &str,
    raw: &Bytes,
) -> Option<Response> {
    if let Some(reply) = container_details(docker, method, parts, query, raw) {
        return Some(reply);
    }
    if let Some(reply) = delete_or_inspect(docker, method, parts) {
        return Some(reply);
    }
    let exists = |name: &str| docker.containers.contains_key(name);
    let reply = match (method, parts) {
        (&Method::POST, ["create"])
            if query_param(query, "name").is_some_and(|name| exists(&name)) =>
        {
            let name = query_param(query, "name").unwrap_or_default();
            let message = format!("Conflict. The container name \"/{name}\" is already in use");
            json_reply(StatusCode::CONFLICT, json!({"message": message}))
        }
        (&Method::POST, ["create"]) => {
            let body: Value = serde_json::from_slice(raw).unwrap_or(Value::Null);
            let name = query_param(query, "name").unwrap_or_default();
            create(docker, &name, body)
        }
        (&Method::POST, [name, "update"]) if exists(name) => update_container(docker, name, raw),
        (&Method::POST, [name, "start" | "restart"]) if exists(name) => {
            start_container(docker, name)
        }
        (&Method::POST, [name, "stop"]) if exists(name) => {
            if let Some(message) = &docker.stop_error {
                return Some(json_reply(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({"message": message}),
                ));
            }
            // 和 Docker 一样：停掉的容器交回网络端点（固定地址让出来），inspect 显示 exited。
            let previous = docker.states.insert(
                name.to_string(),
                json!({"Status": "exited", "Running": false, "ExitCode": 0}),
            );
            docker
                .restartable
                .entry(name.to_string())
                .or_insert(previous);
            StatusCode::OK.into_response()
        }
        (&Method::POST, [name, "kill"])
            if docker
                .kill_error
                .as_ref()
                .is_some_and(|(target, _)| target == name) =>
        {
            let (_, message) = docker.kill_error.take().expect("已检查失败条件");
            json_reply(
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({"message": message}),
            )
        }
        (&Method::POST, [name, "kill"]) if exists(name) => {
            *docker.signals.entry((*name).to_owned()).or_default() += 1;
            gone(true)
        }
        (&Method::POST, [name, "start" | "stop"]) => gone(exists(name)),
        (&Method::POST, [name, "wait"]) if exists(name) => {
            let code = docker.outputs.get(*name).map_or(0, |o| o.0);
            json_reply(StatusCode::OK, json!({"StatusCode": code}))
        }
        (&Method::GET, ["json"]) => list_containers(docker, query),
        _ => return None,
    };
    Some(reply)
}

/// `DELETE /containers/<name>` 和 `GET /containers/<name>/json`；名字对不上时返回 None。
pub(super) fn delete_or_inspect(
    docker: &mut Resources,
    method: &Method,
    parts: &[&str],
) -> Option<Response> {
    let exists = |name: &str| docker.containers.contains_key(name);
    let reply = match (method, parts) {
        (&Method::DELETE, [name])
            if docker
                .remove_error
                .as_ref()
                .is_some_and(|(target, _)| target == name) =>
        {
            let (_, message) = docker.remove_error.as_ref().unwrap();
            json_reply(
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({"message": message}),
            )
        }
        (&Method::DELETE, [name]) => {
            let found = exists(name);
            // start_states 的覆盖保留——它是测试按名字预置的"这个容器起成什么样"，重建后照样适用。
            drop_container(docker, name);
            gone(found)
        }
        (&Method::GET, [name, "json"])
            if docker
                .inspect_error
                .as_ref()
                .is_some_and(|(target, _)| target == name) =>
        {
            let (_, message) = docker.inspect_error.as_ref().unwrap();
            json_reply(
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({"message": message}),
            )
        }
        // 删除中的容器：端点还看得见，再被 inspect 几次才连同容器一起没。
        (&Method::GET, [name, "json"]) if docker.removing.contains_key(*name) => {
            count_inspect(docker, name);
            let left = docker.removing.get_mut(*name).map_or(0, |left| {
                *left = left.saturating_sub(1);
                *left
            });
            if left == 0 {
                drop_container(docker, name);
                gone(false)
            } else {
                inspect_container(docker, name)
            }
        }
        (&Method::GET, [name, "json"]) if exists(name) => {
            count_inspect(docker, name);
            inspect_container(docker, name)
        }
        _ => return None,
    };
    Some(reply)
}

pub(super) fn container_details(
    docker: &mut Resources,
    method: &Method,
    parts: &[&str],
    query: &str,
    raw: &Bytes,
) -> Option<Response> {
    let exists = |name: &str| docker.containers.contains_key(name);
    let reply = match (method, parts) {
        (&Method::GET, [name, "logs"]) if exists(name) => {
            let (_, stdout, stderr) = docker.outputs.get(*name).cloned().unwrap_or_default();
            let mut frames = Vec::new();
            // 和 Docker 一样多路复用：1 是标准输出，2 是标准错误。
            for (stream, text) in [(1u8, stdout), (2, stderr)] {
                if !text.is_empty() {
                    frames.extend_from_slice(&[stream, 0, 0, 0]);
                    frames.extend_from_slice(&u32::try_from(text.len()).unwrap().to_be_bytes());
                    frames.extend_from_slice(text.as_bytes());
                }
            }
            (StatusCode::OK, frames).into_response()
        }
        (&Method::POST, [name, "exec"]) if exists(name) => {
            let body: Value = serde_json::from_slice(raw).unwrap_or(Value::Null);
            let cmd = serde_json::from_value(body["Cmd"].clone()).unwrap_or_default();
            let id = format!("exec{}", docker.execs.len() + 1);
            let created = docker.next_exec;
            docker.next_exec += 1;
            let exec = FakeExec {
                container: (*name).to_owned(),
                cmd,
                stdin: Vec::new(),
                started: false,
                exit_code: None,
                created,
            };
            docker.execs.insert(id.clone(), exec);
            json_reply(StatusCode::CREATED, json!({"Id": id}))
        }
        (&Method::PUT, [name, "archive"]) if exists(name) => {
            docker.archives.insert((*name).to_owned(), raw.to_vec());
            StatusCode::OK.into_response()
        }
        (&Method::GET, [name, "archive"]) if exists(name) => {
            let path = query_param(query, "path").unwrap_or_default();
            match docker.files.get(&((*name).to_owned(), path.clone())) {
                Some(file) => (StatusCode::OK, archive_of(&path, file)).into_response(),
                None => json_reply(
                    StatusCode::NOT_FOUND,
                    json!({"message": format!("Could not find the file {path} in container {name}")}),
                ),
            }
        }
        _ => return None,
    };
    Some(reply)
}
