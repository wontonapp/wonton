//! 目标镜像不支持的组件在切过去之前清掉：compose 项目 `down`，经 API 建的删容器；升级和回滚都一样。
//! 条目和连接器容器在退回旧核心前也要删。

use super::super::fake_host::{NEW, supports};
use super::super::host::Component;
use super::super::state::Outcome;
use super::common::*;

/// 切到一个镜像之前处理它不支持的组件：compose 项目 `down`，经 API 建的删容器。升级和回滚都一样。
#[tokio::test]
async fn components_the_target_does_not_support_are_removed() {
    let s = scene();
    supports(&s.host, NEW, "wonton-egress");
    s.host.world().components = vec![
        Component::Project("wonton-clients".to_owned()),
        Component::Container {
            component: "wonton-egress".to_owned(),
            container: "id-egress".to_owned(),
        },
    ];
    s.run().await;
    assert_eq!(s.state().result, Some(Outcome::Completed));
    assert!(s.host.did("down wonton-clients"));
    assert!(!s.host.did("remove-container id-egress"));

    let s = scene();
    supports(&s.host, NEW, "wonton-egress");
    {
        let mut world = s.host.world();
        world.unhealthy.insert(NEW.to_owned());
        world.components = vec![Component::Container {
            component: "wonton-egress".to_owned(),
            container: "id-egress".to_owned(),
        }];
    }
    s.run().await;
    assert_eq!(s.state().result, Some(Outcome::RolledBack));
    assert!(
        s.host.did("remove-container id-egress"),
        "旧版本没有声明，回滚时删掉"
    );
}

/// 旧核心回退时两个入口容器一起删：目标镜像没声明 `entry`、`connector`，而现有版本的容器还在。
#[tokio::test]
async fn entry_and_connector_containers_go_away_before_an_older_core() {
    let s = scene();
    supports(&s.host, NEW, "wonton-egress");
    s.host.world().components = vec![
        Component::Container {
            component: "entry".to_owned(),
            container: "id-entry".to_owned(),
        },
        Component::Container {
            component: "connector".to_owned(),
            container: "id-connector".to_owned(),
        },
    ];
    s.run().await;
    assert_eq!(s.state().result, Some(Outcome::Completed));
    assert!(s.host.did("remove-container id-entry"));
    assert!(s.host.did("remove-container id-connector"));
    // 目标版本还支持的组件留着。
    assert!(!s.host.did("remove-container id-egress"));
}
