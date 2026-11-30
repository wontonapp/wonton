//! 各行为子模块共用的夹具：临时 Bot 的 outbox、写插件包、卡片回答和安装结果查询。

use super::*;

pub(in crate::mcp) const INSTALL: &str = "wonton__install_plugin";

pub(in crate::mcp) struct Bench {
    pub(in crate::mcp) s: Setup,
    pub(in crate::mcp) outbox: PathBuf,
}

pub(in crate::mcp) async fn bench() -> Bench {
    let (_docker, engine) = FakeDocker::start().await;
    let s = setup(engine, Duration::from_secs(60)).await;
    let id = PluginId::parse("com.example.agent").unwrap();
    let outbox = s.bus.plugins.app_data_dir(&id).join("outbox");
    fs::create_dir_all(&outbox).unwrap();
    // 主人的语言：生产里由 App 写入，卡片和提示按它出中文。
    s.bus.plugins.note_person_languages("owner", Some("zh"));
    Bench { s, outbox }
}

impl Bench {
    /// 写一个插件目录：`manifest` 是 x-wonton 之外的 compose 片段，`x_wonton` 是清单字段。
    /// 顺带写上 compose 引用的 index.html（清单里的 configs 引用它）。
    pub(in crate::mcp) fn write_package(&self, dir: &str, services: &str, x_wonton: &str) {
        let compose = format!("name: app\n{services}\nx-wonton:\n{x_wonton}");
        self.write(dir, "docker-compose.yml", &compose);
        self.write(dir, "index.html", "<h1>你好</h1>");
    }

    pub(in crate::mcp) fn write(&self, dir: &str, path: &str, content: &str) {
        let path = self.outbox.join(dir).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    pub(in crate::mcp) fn other(&self) -> crate::mcp::Caller {
        let title = [("zh".to_owned(), "别的 Bot".to_owned())].into();
        crate::mcp::Caller::new(PluginId::parse("com.example.other").unwrap(), Some(&title))
    }

    /// 在后台以另一个身份调用，好在等确认时回答。
    pub(in crate::mcp) fn spawn_as(
        &self,
        caller: &crate::mcp::Caller,
        tool: &str,
        args: Value,
    ) -> tokio::task::JoinHandle<rmcp::model::CallToolResult> {
        let (bus, tool, caller) = (self.s.bus.clone(), tool.to_owned(), caller.clone());
        let request = rmcp::model::CallToolRequestParams::new(tool)
            .with_arguments(args.as_object().cloned().unwrap_or_default());
        tokio::spawn(async move { bus.call(&caller, request, std::future::pending()).await })
    }

    /// 发卡片的安装：回答第 `nth` 张卡片，返回那次调用的结果。
    pub(in crate::mcp) async fn installed_with_answer(
        &self,
        dir: &str,
        nth: usize,
        answer: Answer,
    ) {
        let call = self.s.spawn(INSTALL, json!({"dir": dir}));
        let card = self.s.cards.wait_for(nth).await;
        self.s.answer(&card.id, answer).unwrap();
        call.await.unwrap();
    }

    pub(in crate::mcp) fn writer(&self, id: &str) -> Option<wonton_protocol::PluginWriter> {
        let id = PluginId::parse(id).unwrap();
        self.s.bus.plugins.writer(&id).unwrap()
    }

    pub(in crate::mcp) fn installed(&self, id: &str) -> bool {
        self.s.manager.list().iter().any(|p| p.id.as_str() == id)
    }
}

/// docker.socket 权限要配上对应的挂载（ADR-0036），卡片前的 fits_host 会核对。
pub(in crate::mcp) fn plain_root(id: &str, version: &str) -> (&'static str, String) {
    let (_, x_wonton) = plain(id, version, "docker.socket");
    let services = "services:
  web:
    image: nginx:1.29-alpine
    init: true
    configs:
      - {source: page, target: /srv/index.html}
    volumes:
      - /var/run/docker.sock:/var/run/docker.sock
configs:
  page: {file: index.html}
";
    (services, x_wonton)
}

pub(in crate::mcp) fn plain(id: &str, version: &str, permissions: &str) -> (&'static str, String) {
    // 没有 webui 和健康检查：FakeDocker 起不了网页，等健康检查只会超时。
    // index.html 挂进插件包，摘要跟着内容走。
    (
        "services:
  web:
    image: nginx:1.29-alpine
    init: true
    configs:
      - {source: page, target: /srv/index.html}
configs:
  page: {file: index.html}
",
        format!(
            "  spec: '{spec}'\n  id: {id}\n  version: {version}\n  kind: app\n  \
             title: {{zh: 你好, en: Hello}}\n  description: {{zh: Agent 写的页面, en: A page}}\n  \
             permissions: [{permissions}]\n",
            spec = crate::plugin::store_info::SPEC_VERSION,
        ),
    )
}
