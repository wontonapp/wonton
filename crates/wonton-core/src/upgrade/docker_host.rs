//! 真的主机：经 Docker API 和镜像里的 `docker-compose` 文件操作（ADR-0025）。

use std::path::PathBuf;

use crate::plugin::docker::Engine;
use crate::plugin::languages::Languages;

mod compose;
mod containers;
mod errors;
mod host_impl;
mod images;
mod listing;
mod updater;

pub use self::compose::COMPOSE_BIN;

/// 每次用时读主人最近一次请求的语言：后台写文字（检查、更新器）按它写（ADR-0043）。
pub type OwnerLanguages = Box<dyn Fn() -> Languages + Send + Sync>;

pub struct DockerHost {
    engine: Engine,
    compose: PathBuf,
    owner_languages: OwnerLanguages,
}

impl DockerHost {
    pub fn new(engine: Engine, owner_languages: OwnerLanguages) -> Self {
        Self::with_compose(engine, PathBuf::from(COMPOSE_BIN), owner_languages)
    }

    pub fn with_compose(engine: Engine, compose: PathBuf, owner_languages: OwnerLanguages) -> Self {
        Self {
            engine,
            compose,
            owner_languages,
        }
    }

    fn langs(&self) -> Languages {
        (self.owner_languages)()
    }
}
