//! 按 compose 项目和管理标签列出容器、组件。

use std::collections::HashMap;

use bollard::models::{ContainerInspectResponse, RestartPolicyNameEnum};
use bollard::query_parameters::ListContainersOptionsBuilder;

use super::super::host::{Component, Result, ServiceContainer};
use super::super::{LABEL_COMPONENT, LABEL_MANAGED_BY, PROJECT};
use super::DockerHost;
use super::errors::{bollard_message, failed};

impl DockerHost {
    pub(super) async fn list_project(&self, project: &str) -> Result<Vec<ServiceContainer>> {
        let filters = HashMap::from([(
            "label".to_owned(),
            vec![format!("com.docker.compose.project={project}")],
        )]);
        let options = ListContainersOptionsBuilder::default()
            .all(true)
            .filters(&filters)
            .build();
        let listed = self
            .engine
            .docker
            .list_containers(Some(options))
            .await
            .map_err(|e| failed(bollard_message(e)))?;
        let mut containers = Vec::new();
        for id in listed.into_iter().filter_map(|c| c.id) {
            // 列表和查询之间容器可能刚好被换掉了。
            if let Some(info) = self.inspect(&id).await? {
                containers.push(service_container(id, info));
            }
        }
        Ok(containers)
    }

    pub(super) async fn list_components(&self) -> Result<Vec<Component>> {
        let filters =
            HashMap::from([("label".to_owned(), vec![format!("{LABEL_MANAGED_BY}=core")])]);
        let options = ListContainersOptionsBuilder::default()
            .all(true)
            .filters(&filters)
            .build();
        let listed = self
            .engine
            .docker
            .list_containers(Some(options))
            .await
            .map_err(|e| failed(bollard_message(e)))?;
        let mut components = Vec::new();
        for container in listed {
            let labels = container.labels.unwrap_or_default();
            let found = if let Some(project) = labels.get("com.docker.compose.project") {
                (project != PROJECT).then(|| Component::Project(project.clone()))
            } else if let (Some(component), Some(id)) = (labels.get(LABEL_COMPONENT), container.id)
            {
                Some(Component::Container {
                    component: component.clone(),
                    container: id,
                })
            } else {
                None
            };
            if let Some(found) = found
                && !components.contains(&found)
            {
                components.push(found);
            }
        }
        Ok(components)
    }
}

fn service_container(id: String, info: ContainerInspectResponse) -> ServiceContainer {
    let image_id = info.image.unwrap_or_default();
    let config = info.config.unwrap_or_default();
    let labels = config.labels.unwrap_or_default();
    let state = info.state.unwrap_or_default();
    let policy = info
        .host_config
        .and_then(|h| h.restart_policy)
        .and_then(|p| p.name);
    let long_running = !matches!(
        policy,
        None | Some(RestartPolicyNameEnum::EMPTY | RestartPolicyNameEnum::NO)
    );
    ServiceContainer {
        id,
        name: info
            .name
            .unwrap_or_default()
            .trim_start_matches('/')
            .to_owned(),
        service: labels
            .get("com.docker.compose.service")
            .cloned()
            .unwrap_or_default(),
        image: config.image.unwrap_or_default(),
        image_id,
        status: state.status.map(|s| s.to_string()).unwrap_or_default(),
        health: state.health.and_then(|h| h.status).map(|s| s.to_string()),
        exit_code: state.exit_code.unwrap_or(0),
        restart_count: info.restart_count.unwrap_or(0),
        long_running,
        volumes: info
            .mounts
            .unwrap_or_default()
            .into_iter()
            .filter(|m| {
                m.typ
                    .as_deref()
                    .is_some_and(|t| t.eq_ignore_ascii_case("volume"))
            })
            .filter_map(|m| m.name)
            .collect(),
    }
}
