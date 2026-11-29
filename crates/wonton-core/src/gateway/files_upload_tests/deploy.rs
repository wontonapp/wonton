//! 部署文件里的 tusd：两份 compose 一致，系统服务用插件抢不走的名字。

use super::*;

/// 部署文件里的 tusd，只列要用的字段。
#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
pub(in crate::gateway) struct TusdService {
    pub(in crate::gateway) image: String,
    pub(in crate::gateway) environment: std::collections::BTreeMap<String, String>,
    pub(in crate::gateway) command: Vec<String>,
    pub(in crate::gateway) read_only: bool,
    pub(in crate::gateway) cap_drop: Vec<String>,
    pub(in crate::gateway) security_opt: Vec<String>,
}

pub(in crate::gateway) fn deployed_tusd(compose: &str) -> TusdService {
    #[derive(serde::Deserialize)]
    struct Compose {
        services: Services,
    }
    #[derive(serde::Deserialize)]
    struct Services {
        tusd: TusdService,
    }
    serde_saphyr::from_str::<Compose>(compose)
        .unwrap()
        .services
        .tusd
}

#[test]
fn both_compose_files_run_the_same_tusd() {
    let without_port = |compose| {
        let mut tusd = deployed_tusd(compose);
        tusd.command
            .retain(|flag| !flag.starts_with("-hooks-http="));
        tusd
    };
    let install = without_port(crate::install::COMPOSE);
    assert_eq!(
        install,
        without_port(include_str!("../../../../../deploy/dev/core/compose.yaml"))
    );
    assert!(install.image.contains("@sha256:"), "镜像按摘要固定");
    assert!(install.read_only);
    assert_eq!(install.cap_drop, ["ALL"]);
    assert_eq!(install.security_opt, ["no-new-privileges:true"]);
}

/// 核心接在每个插件网络上，插件的服务名会成为那里的别名。核心访问系统服务用的名字必须带点（服务名不能带点），而且确实是那个服务的别名。
#[test]
fn the_core_reaches_system_services_by_names_plugins_cannot_take() {
    #[derive(serde::Deserialize)]
    struct Compose {
        services: std::collections::BTreeMap<String, Service>,
    }
    #[derive(serde::Deserialize)]
    struct Service {
        #[serde(default)]
        environment: Value,
        #[serde(default)]
        networks: Value,
    }
    for compose in [
        crate::install::COMPOSE,
        include_str!("../../../../../deploy/dev/core/compose.yaml"),
    ] {
        let compose: Compose = serde_saphyr::from_str(compose).unwrap();
        let env = &compose.services["core"].environment;
        for (variable, service) in [
            ("WONTON_OIDC_ADMIN_URL", "hydra"),
            ("WONTON_OIDC_PUBLIC_URL", "hydra"),
            ("WONTON_MATRIX_URL", "tuwunel"),
            ("WONTON_TUSD_URL", "tusd"),
        ] {
            let url = url::Url::parse(env[variable].as_str().unwrap()).unwrap();
            let host = url.host_str().unwrap();
            assert!(host.ends_with(".wonton.internal"), "{variable}: {host}");
            let aliases = &compose.services[service].networks["core"]["aliases"];
            assert!(
                aliases.as_array().unwrap().iter().any(|a| a == host),
                "{service} 没有别名 {host}"
            );
        }
    }
}
