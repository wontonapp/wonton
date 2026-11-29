//! `auth: credentials` 的状态机（ADR-0021「专用密码」）：假 exec 按队列给结果，不起 Docker。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::BoxFuture;

use super::super::fake_docker::FakeDocker;
use super::super::{PluginId, PluginManager};
use super::manager::manager_with;
use super::{langs, package};
use crate::clients::credentials::{
    COMMAND_TIMEOUT, CredentialError, CredentialExec, ExecError, ExecOutput, Verify,
};
use crate::clients::passwords::{PasswordError, PasswordStore, State};
use crate::clients::pending::{Issue, Settle};

#[derive(Debug, Clone)]
enum Step {
    Ok(i64, &'static str, &'static str),
    Out(String),
    Timeout,
    Engine,
}

#[derive(Debug, Clone)]
struct Call {
    argv: Vec<String>,
    stdin: Option<String>,
}

#[derive(Default)]
struct Script {
    queue: Mutex<VecDeque<Step>>,
    calls: Mutex<Vec<Call>>,
}

impl Script {
    fn push(&self, steps: impl IntoIterator<Item = Step>) {
        self.queue.lock().unwrap().extend(steps);
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    fn ops(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .map(|call| call.argv[1].clone())
            .collect()
    }

    fn stdins(&self) -> Vec<Option<String>> {
        self.calls().into_iter().map(|call| call.stdin).collect()
    }
}

impl CredentialExec for Script {
    fn exec<'a>(
        &'a self,
        _container: &'a str,
        argv: &'a [String],
        stdin: Option<&'a [u8]>,
        _timeout: Duration,
    ) -> BoxFuture<'a, Result<ExecOutput, ExecError>> {
        Box::pin(async move {
            self.calls.lock().unwrap().push(Call {
                argv: argv.to_vec(),
                stdin: stdin.map(|bytes| String::from_utf8_lossy(bytes).into_owned()),
            });
            match self.queue.lock().unwrap().pop_front() {
                Some(Step::Out(stdout)) => Ok(ExecOutput {
                    exit_code: 0,
                    stdout,
                    stderr: String::new(),
                }),
                Some(Step::Ok(code, stdout, stderr)) => Ok(ExecOutput {
                    exit_code: code,
                    stdout: stdout.to_owned(),
                    stderr: stderr.to_owned(),
                }),
                Some(Step::Timeout) => Err(ExecError::Timeout),
                Some(Step::Engine) => Err(ExecError::Engine("容器没了".into())),
                // 没排的就当成功：安装时的首次共享签发也会走这里。
                None => Ok(ExecOutput {
                    exit_code: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                }),
            }
        })
    }
}

fn manifest(auth: &str) -> String {
    package(
        "  web:\n    image: nginx\n",
        &format!(
            "  permissions: [network.clients]\n  clients:\n    http:\n      service: web\n      port: 3000\n      auth:\n        credentials:\n{auth}"
        ),
    )
    .replace("spec: '0.5'", "spec: '0.13'")
}

const PER_CLIENT: &str = "          issue: [pw, issue, '{name}']\n          verify: [pw, verify, '{name}']\n          revoke: [pw, revoke, '{name}']\n          ends_sessions: false\n";

struct Home {
    manager: Arc<PluginManager>,
    script: Arc<Script>,
    id: PluginId,
    dir: tempfile::TempDir,
}

async fn home(auth: &str) -> Option<Home> {
    let (docker, engine) = FakeDocker::start().await;
    docker.on_exec_output(|_, _, _| (0, String::new(), String::new()));
    let dir = tempfile::tempdir().unwrap();
    let manager = Arc::new(manager_with(engine, &dir));
    let script = Arc::new(Script::default());
    manager.set_credential_exec(script.clone());
    let id = PluginId::parse("app.test").unwrap();
    if let Err(error) = manager
        .install(
            &manifest(auth),
            &[wonton_protocol::manifest::Permission::NetworkClients],
            langs(),
        )
        .await
    {
        panic!("install 失败: {error:#?}");
    }
    Some(Home {
        manager,
        script,
        id,
        dir,
    })
}

fn store(home: &Home) -> Arc<PasswordStore> {
    home.manager.client_passwords.clone().unwrap()
}

async fn shared_home() -> Home {
    // 共享清单：必须有 rotate，不能有 revoke。
    let auth = "          per_client: false\n          rotate: [pw, rotate, '{name}']\n          issue: [pw, issue, '{name}']\n          ends_sessions: false\n";
    home(auth).await.unwrap()
}

async fn shared_generated_home() -> Home {
    let auth = "          per_client: false\n          generates: true\n          verify: [pw, verify, '{name}']\n          rotate: [pw, rotate, '{name}']\n          issue: [pw, issue, '{name}']\n          ends_sessions: false\n";
    home(auth).await.unwrap()
}

mod deferred;
mod generate;
mod issue;
mod readiness;
mod reconcile;
mod revoke;
mod shared;
mod verify;
