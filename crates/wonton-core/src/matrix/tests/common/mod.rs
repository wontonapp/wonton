use std::collections::BTreeSet;

use super::super::fake::Fake;
use super::super::{BotSpec, Matrix};
use crate::config::MatrixConfig;
use crate::http::HttpClient;

pub(super) async fn connect(dir: &tempfile::TempDir, config: &MatrixConfig) -> Matrix {
    Matrix::connect(config, dir.path(), HttpClient::new())
        .await
        .unwrap()
}

pub(super) fn spec<'a>(localpart: &'a str, taken: &'a BTreeSet<String>) -> BotSpec<'a> {
    BotSpec {
        localpart,
        taken,
        previous: None,
        device_name: "Wonton 插件 app.echo",
        display_name: "回声",
        avatar: None,
        owner: "owner",
    }
}

pub(super) fn members(fake: &Fake, room: &str) -> BTreeSet<String> {
    fake.state().rooms[room].members.clone()
}
