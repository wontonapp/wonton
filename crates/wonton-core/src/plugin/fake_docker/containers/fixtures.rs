//! 给测试预置容器、网络端点、状态和创建记录。

use serde_json::{Value, json};

use super::super::{FakeDocker, Labels, owned_by};
use super::lifecycle::drop_container;

impl FakeDocker {
    /// 放进一个运行中的容器，比如核心重启前就装好的插件的容器。
    pub fn add_container(&self, name: &str, plugin: &str) {
        self.lock()
            .containers
            .insert(name.to_owned(), owned_by(plugin));
    }

    /// 放进一个不是核心创建的容器，`body` 是创建它的请求。
    pub fn add_stranger_container(&self, name: &str, body: Value) {
        let mut docker = self.lock();
        docker.containers.insert(name.to_owned(), Labels::new());
        let networks = body["NetworkingConfig"]["EndpointsConfig"].as_object();
        for (network, endpoint) in networks.into_iter().flatten() {
            docker
                .endpoints
                .entry(network.clone())
                .or_default()
                .insert(name.to_owned(), endpoint.clone());
        }
        docker.created.insert(name.to_owned(), body);
    }

    /// 把容器接进网络，如核心升级前的容器。
    pub fn add_endpoint(&self, network: &str, container: &str, endpoint: Value) {
        self.lock()
            .endpoints
            .entry(network.to_owned())
            .or_default()
            .insert(container.to_owned(), endpoint);
    }

    /// 让这个名字的容器（现在的或之后创建的）报告给定的状态，如
    /// `{"Status": "exited", "ExitCode": 0}`。
    pub fn set_state(&self, container: &str, state: Value) {
        let mut docker = self.lock();
        docker.restartable.remove(container);
        docker.states.insert(container.to_owned(), state);
    }

    /// 容器从 Docker 里不见了（被外部删掉）：连创建记录和归档一起清，模拟它没出现过。
    pub fn remove(&self, container: &str) {
        let mut docker = self.lock();
        drop_container(&mut docker, container);
        docker.created.remove(container);
        docker.archives.remove(container);
    }

    /// 容器被标了删除（`docker rm` 或 Compose 换容器）：端点还在，断开被 Docker 拒绝；
    /// 再被 inspect `inspects_left` 次之后容器连同端点一起没。
    pub fn mark_removing(&self, container: &str, inspects_left: u32) {
        self.lock()
            .removing
            .insert(container.to_owned(), inspects_left);
    }

    pub fn set_start_state(&self, container: &str, state: Value) {
        self.lock().start_states.insert(container.to_owned(), state);
    }

    /// 这个名字的容器（之后创建的）跑完时的退出码和输出。
    pub fn set_output(&self, container: &str, code: i64, stdout: &str, stderr: &str) {
        let output = (code, stdout.to_owned(), stderr.to_owned());
        self.lock().outputs.insert(container.to_owned(), output);
    }

    /// 放进一个从 `image` 创建的运行中的容器，比如核心自己的容器。
    pub fn add_image_container(&self, name: &str, image: &str) {
        let mut docker = self.lock();
        docker.containers.insert(name.to_owned(), Labels::new());
        docker
            .created
            .insert(name.to_owned(), json!({"Image": image}));
    }

    /// 放进一个核心容器：跑着的镜像 ID 和创建时的镜像引用（`Config.Image`）可以不一样，
    /// 模拟核心镜像的标签已被移走（#666）。
    pub fn add_core_container(&self, name: &str, image_id: &str, reference: &str) {
        let mut docker = self.lock();
        docker.containers.insert(name.to_owned(), Labels::new());
        docker.created.insert(
            name.to_owned(),
            json!({"Image": image_id, "Config": {"Image": reference}}),
        );
    }
}
