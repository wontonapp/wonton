//! 让接下来的创建、启动、停、kill、inspect、删除按需失败。

use super::super::FakeDocker;

impl FakeDocker {
    pub fn fail_stops(&self, message: Option<&str>) {
        self.lock().stop_error = message.map(str::to_owned);
    }

    pub fn fail_starts(&self, message: Option<&str>) {
        self.lock().start_error = message.map(str::to_owned);
    }

    /// 下一次创建指定容器时返回错误；消费后自动恢复正常。
    pub fn fail_next_create(&self, container: &str, message: &str) {
        self.lock().create_error = Some((container.to_owned(), message.to_owned()));
    }

    /// 让这个容器的 inspect（`GET /containers/{name}/json`）一直报这个错；`None` 恢复。
    pub fn fail_inspect(&self, container: &str, message: Option<&str>) {
        self.lock().inspect_error = message.map(|m| (container.to_owned(), m.to_owned()));
    }

    /// 下一次 kill 失败；开关测试改用管理端口后暂时没调用方，留给以后按信号路径重测。
    #[allow(dead_code)]
    pub fn fail_next_kill(&self, container: &str, message: &str) {
        self.lock().kill_error = Some((container.to_owned(), message.to_owned()));
    }

    pub fn fail_remove(&self, container: &str, message: Option<&str>) {
        self.lock().remove_error =
            message.map(|message| (container.to_owned(), message.to_owned()));
    }
}
