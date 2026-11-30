use hyper::Method;
use wonton_protocol::media::PATH_CAPABILITIES;
use wonton_protocol::media::provider::{ItemsPage, ItemsQuery, ProviderCapabilities};

use super::Reply;
use super::client::MediaSourceClient;

impl MediaSourceClient {
    pub(crate) async fn capabilities(&self, user: &str) -> Reply<ProviderCapabilities> {
        self.json(Method::GET, PATH_CAPABILITIES, user, None::<&()>)
            .await
    }

    pub(crate) async fn items(&self, user: &str, query: &ItemsQuery) -> Reply<ItemsPage> {
        self.json(Method::GET, &query.path(), user, None::<&()>)
            .await
    }
}
