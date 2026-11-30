//! 测试查看假 Docker 里容器、端点和创建记录的只读接口。

use serde_json::Value;

use super::super::FakeDocker;

impl FakeDocker {
    pub fn containers(&self) -> Vec<String> {
        self.lock().containers.keys().cloned().collect()
    }

    /// 容器在网络里的端点。
    pub fn endpoint(&self, network: &str, container: &str) -> Option<Value> {
        self.lock().endpoints.get(network)?.get(container).cloned()
    }

    /// 这个容器被 inspect 过的次数。
    pub fn inspect_count(&self, container: &str) -> u32 {
        self.lock()
            .inspect_count
            .get(container)
            .copied()
            .unwrap_or_default()
    }

    /// 容器连端点一起没掉时已发生的写操作条数；还没没掉时 `None`。
    pub fn removed_at(&self, container: &str) -> Option<usize> {
        self.lock().removed_at.get(container).copied()
    }

    /// 容器最近一次创建时的环境变量。
    pub fn env(&self, container: &str) -> Vec<String> {
        let created = self.created(container).unwrap_or_default();
        let env = created["Env"].as_array().cloned().unwrap_or_default();
        env.iter()
            .filter_map(|e| e.as_str().map(str::to_owned))
            .collect()
    }

    /// 容器最近一次创建时的请求。
    pub fn created(&self, container: &str) -> Option<Value> {
        self.lock().created.get(container).cloned()
    }

    /// 容器被创建过的次数（重建会计数）。
    pub fn creations(&self, container: &str) -> u32 {
        self.lock()
            .creation_count
            .get(container)
            .copied()
            .unwrap_or(0)
    }
}
