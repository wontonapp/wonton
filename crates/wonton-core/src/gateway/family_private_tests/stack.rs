//! 起栈：[`Bed`] 的装配，装好私人 Bot 插件的临时目录、假 Docker、假 Matrix 和网关。

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;
use std::time::Duration;

use crate::config::PublicUrls;
use crate::gateway::Gateway;
use crate::gateway::fakes::loopback_tunnel;
use crate::gateway::tests::{CORE, TOKEN, owner};
use crate::http::HttpClient;
use crate::matrix::{Matrix, fake};
use crate::members::Members;
use crate::owner::OwnerStore;
use crate::plugin::docker::Engine;
use crate::plugin::fake_docker::FakeDocker;
use crate::plugin::image_worker::ImageWorker;
use crate::plugin::languages::Languages;
use crate::plugin::lifecycle::LifecycleConfig;
use crate::plugin::store::Store;
use crate::plugin::{PluginId, PluginManager};
use crate::roles::Roles;
use crate::tunnel::Tunnel;

use super::common::{AGENT, Bed, PACKAGE};

impl Bed {
    pub(super) async fn start() -> Self {
        Self::start_custom(None, true).await
    }

    /// `owner` 传 Some 时用它当数据属主（测别人属主的行为）；`files` 传 false 时不装 Files 服务：
    /// 装服务会以数据属主建 core/files，非 root 下 chown 给别的用户必 EPERM，恰是被测行为。
    pub(super) async fn start_custom(
        owner: Option<crate::plugin::hostdir::Owner>,
        files: bool,
    ) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (docker, engine) = FakeDocker::start().await;
        let (fake, config) = fake::start().await;
        let matrix = Arc::new(
            Matrix::connect(&config, &dir.path().join("core"), HttpClient::new())
                .await
                .unwrap(),
        );
        let (tunnel, members) = loopback_tunnel(dir.path()).await;
        let ids = fs::metadata(dir.path()).unwrap();
        let gateway = Self::gateway(
            dir.path(),
            engine.clone(),
            matrix.clone(),
            tunnel,
            members,
            owner.unwrap_or(crate::plugin::hostdir::Owner {
                uid: ids.uid(),
                gid: ids.gid(),
            }),
            files,
            None,
            None,
        );
        gateway
            .plugins
            .set_default_bot_plugin(Some(PluginId::parse(AGENT).unwrap()));
        let permissions = vec![
            "matrix.bot".parse().unwrap(),
            "storage.home:write".parse().unwrap(),
        ];
        gateway
            .plugins
            .install(PACKAGE, &permissions, Languages::default())
            .await
            .unwrap();
        Self {
            dir,
            docker,
            engine,
            fake,
            matrix,
            gateway,
        }
    }

    /// `docker` 是真实 Docker 测试的实例：资源名带上它，等健康按生产时限。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn gateway(
        dir: &std::path::Path,
        engine: Engine,
        matrix: Arc<Matrix>,
        tunnel: Tunnel,
        members: Arc<Members>,
        data_owner: crate::plugin::hostdir::Owner,
        files: bool,
        docker: Option<&crate::plugin::names::Instance>,
        media: Option<Arc<crate::media::Media>>,
    ) -> Arc<Gateway> {
        let profile = OwnerStore::for_test(dir, &owner());
        let public = PublicUrls {
            scheme: "http".into(),
            base_domain: CORE.into(),
            port: 18480,
        };
        let config = LifecycleConfig {
            public: public.clone(),
            data_dir: dir.to_owned(),
            apps_dir: dir.join("apps"),
            shares_dir: dir.join("shares"),
            relay_dir: dir.join("relay"),
            core_container: None,
            tz: "UTC".into(),
            puid: data_owner.uid,
            pgid: data_owner.gid,
            install_timeout: match docker {
                Some(_) => crate::config::DEFAULT_INSTALL_TIMEOUT,
                None => Duration::from_secs(5),
            },
            owner: "owner".into(),
            profile: profile.clone(),
            gateway_port: 8080,
            plugin_slice: None,
            instance: docker.cloned().unwrap_or_default(),
        };
        let plugins = Arc::new(
            PluginManager::new(
                engine,
                Store::open(dir.join("plugins")).unwrap(),
                HttpClient::new(),
                None,
                config,
                ImageWorker::in_process(),
            )
            .with_matrix(Some(matrix.clone())),
        );
        let gateway = Gateway::new(
            public,
            profile,
            TOKEN.into(),
            members,
            plugins,
            None,
            HttpClient::new(),
            tunnel,
        )
        .with_roles(Arc::new(Roles::open(dir.join("roles.json")).unwrap()))
        .with_matrix(Some(matrix));
        let files = files.then(|| super::files::service(&gateway));
        Arc::new(gateway.with_files(files).with_media(media))
    }
}
