use reqwest::Method;
use wonton_protocol::FileId;

use crate::files::api::{Api, checked, interrupted};

/// 取消：连核心那边传了一半的内容一起删。删不掉也不要紧，核心 24 小时后自己清。
pub(crate) async fn abort(api: Api, file: FileId) {
    let response = api
        .tus(Method::DELETE, &Api::upload_path(&file))
        .send()
        .await;
    let done = match response {
        Ok(response) => checked(response).await.map(drop),
        Err(e) => Err(interrupted(e)),
    };
    if let Err(problem) = done {
        tracing::info!(file = %file, ?problem, "could not delete the partial upload on the home server");
    }
}
