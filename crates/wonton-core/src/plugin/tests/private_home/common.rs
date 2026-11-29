//! 共用的清单、Bed（假 Docker + 假 Matrix + 成员和角色）和 home 挂载读取。

use super::*;

pub(crate) fn compose(image: &str) -> String {
    super::super::package(
        &format!("  bot:\n    image: {image}\n    command: ['sleep', 'infinity']\n    volumes: ['${{WONTON_BOT_DATA}}:/data']\n    environment:\n      TOKEN: ${{WONTON_MATRIX_ACCESS_TOKEN}}\n      USER: ${{WONTON_MATRIX_USER_ID}}\n  web:\n    image: {image}\n    command: ['sleep', 'infinity']"),
        "  agent: {protocol: matrix}\n  bots: {services: [bot]}\n  permissions: [matrix.bot, storage.home:write]",
    ).replace("kind: app", "kind: agent")
}

pub(crate) fn id() -> PluginId {
    PluginId::parse("app.test").unwrap()
}
pub(crate) fn permissions() -> Vec<Permission> {
    vec![Permission::MatrixBot, "storage.home:write".parse().unwrap()]
}
pub(crate) fn container(bot: &str) -> String {
    super::super::super::names::Instance::default().bot_container("app-test", "bot", bot)
}
pub(crate) fn mount(docker: &FakeDocker, bot: &str) -> Value {
    docker.created(&container(bot)).unwrap()["HostConfig"]["Mounts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|mount| mount["Target"] == "/wonton/home")
        .unwrap()
        .clone()
}

pub(crate) struct Bed {
    pub(crate) dir: tempfile::TempDir,
    pub(crate) docker: FakeDocker,
    pub(crate) matrix: crate::matrix::fake::Fake,
    pub(crate) manager: PluginManager,
    pub(crate) roles: Arc<Roles>,
}
impl Bed {
    pub(crate) async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let (docker, engine) = FakeDocker::start().await;
        let (matrix, cfg) = crate::matrix::fake::start().await;
        let client = crate::matrix::Matrix::connect(
            &cfg,
            &dir.path().join("core"),
            crate::http::HttpClient::new(),
        )
        .await
        .unwrap();
        let manager = manager_in_container(engine, &dir).with_matrix(Some(Arc::new(client)));
        let members = Arc::new(Members::open(dir.path().join("members.json")).unwrap());
        let roles = Arc::new(Roles::initial());
        let mut role = roles.get("family").unwrap().permissions;
        role.ai = AiLevel::SelfConfirms;
        roles
            .update(
                "family",
                &RoleDraft {
                    name: "Family".into(),
                    permissions: role,
                },
            )
            .unwrap();
        for name in ["alice", "bob"] {
            let mut member = MemberRecord::for_test(name);
            member.status = MemberStatus::Joined;
            member.role_id = "family".into();
            members.invite(member).unwrap();
            members.mark_joined(name).unwrap();
        }
        manager.attach_person_state(members, roles.clone());
        manager
            .install(&compose("echo"), &permissions(), super::super::langs())
            .await
            .unwrap();
        Self {
            dir,
            docker,
            matrix,
            manager,
            roles,
        }
    }
}
